# The provider and model framework

Written 2026-11-17 by Claude Code / Sonnet 5.5 (design only; nothing here is built). Needed because the owner
expects "a lot of model providers and api providers", and the product plan (`STUDIO-UX-PLAN.md`) draws its
Models and Generate screens from this registry.

## 1. What exists, and why it will not stretch

`topslate-providers` has one trait for each job (`ImageGenerator`, `SpeechSynthesizer`, `Transcriber`,
`MusicGenerator`, `Researcher`, `TextGenerator`) and a `Providers` bundle that holds exactly one of each. The
data files (`data/providers/*.toml`) list models and prices for three providers. What that gives us: a spend
gate in front of every call (`check_budget`, caps, estimates that are never lower than the bill), keys only
in the Keychain, recorded calls (`CallRecord`), free stand-ins, and sidecars for local models.

What it cannot do: (a) hold many providers for the same job and let a person pick; (b) video, lip sync,
upscaling, background removal, image editing or any new kind of job; (c) a job that takes minutes (submit,
wait, fetch) and survives the app being closed; (d) each model's own controls (length, camera, first and last
frame, seed); (e) a new provider without a new Rust file.

## 2. The shape of the new layer

Four ideas, each small.

**Capability.** A named kind of job with a fixed input and output: `text`, `research`, `image`,
`image_edit`, `video` (with the inputs it accepts: prompt, first frame, last frame, reference images, a video
to extend, audio), `lipsync`, `speech`, `music`, `transcribe`, `upscale`, `background_removal`. Rust defines
what a capability's request and result look like; a data file never invents one.

**Model entry** (data, `data/models/*.toml`, one file per provider). For each model: the provider, the name,
which capabilities it has, the **controls it accepts**, its **price rule**, its **job style**, limits, and a
`read_on` date and source URL (rule 2.3: prices live in data and are read from the page). Controls are
declared, not coded:

```toml
[[model]]
id = "example-video-1"            # what the app calls it
provider = "example"
name = "Example Video 1"
capabilities = ["video"]
inputs = ["prompt", "first_frame", "last_frame"]      # what it can take beside the prompt
job = "async"                     # instant | async
read_on = "2026-11-17"
source = "https://…"              # the page the numbers came from
[[model.control]]
key = "duration_seconds"; kind = "choice"; values = [5, 10]; default = 5
[[model.control]]
key = "aspect"; kind = "choice"; values = ["16:9", "9:16", "1:1"]; default = "16:9"
[[model.control]]
key = "camera"; kind = "choice"; values = ["static", "pan_left", "pan_right", "dolly_in", "orbit"]; default = "static"
[[model.control]]
key = "seed"; kind = "integer"; optional = true
[model.price]
per = "second"                    # per_request | per_second | per_image | per_token | per_megapixel
by = { duration_seconds = "0.07" }   # decimal dollars as text, read exactly
```
The Generate screen draws its controls from this; the estimate is computed from the same entry, so the screen
and the spend gate can never disagree.

**Adapter.** What talks to a service. Three kinds:
1. **Built-in** (Rust): the ones we already have and any with an unusual protocol.
2. **Recipe** (data): a generic HTTP adapter driven by a file that says how to authenticate, how to build the
   request from the controls, how to start a job, how to poll it, and where the result is in the reply
   (below). Most providers are this, so adding one is a data file.
3. **Sidecar** (a separate local program, as now) for local models.

**Job.** A long-running generation is a durable record: submitted, waiting, ready, fetched, or failed, with
the provider's own id. It survives the app closing (the job log already is durable: `topslate-jobs`); on start
the app resumes waiting jobs. Cancelling stops polling and says whether the provider can refund (usually not).

## 3. The recipe file

A recipe is plain data the program reads; it contains no code. It names the pieces a provider's API needs:

```toml
[provider]
id = "example"
name = "Example"
base_url = "https://api.example.com/"       # https only; the host is the only host this recipe may reach
auth = { header = "Authorization", scheme = "Bearer", key_name = "example_api_key" }   # kept in the Keychain
[start]                                      # how a generation is begun
method = "POST"; path = "v1/videos"
body = '{"prompt": "{{prompt}}", "duration": {{duration_seconds}}, "aspect_ratio": "{{aspect}}"}'
job_id = "$.id"                              # where the job's id is in the reply
[poll]
path = "v1/videos/{{job_id}}"; every_seconds = 5; give_up_after_seconds = 900
state = "$.status"; ready = ["succeeded"]; failed = ["failed", "canceled"]; error = "$.error.message"
[result]
url = "$.output.video_url"                   # fetched only from the recipe's own host or a host it lists
```
**Rules that keep this safe** (each is a test): the host list is closed; only `https`; a response is size-limited
and time-limited; the result URL's host must be in the recipe's list; a downloaded file is probed by the media
helper before it is kept (as every file is today); a key is only ever put in the auth header, never in a URL,
a log or an error; a recipe cannot read files, run anything or reach a local address. JSON paths use a small
fixed subset (`$.a.b[0]`). The recipe's template language has no loops or logic: substitution only.

## 4. The spend gate stays in front of everything

Every adapter, whatever its kind, is called through the same wrapper: **estimate from the model entry, check
the caps and the approval (`decide`, `check_budget`), only then call**. A recipe cannot skip or change it;
there is no way to say "free" in a recipe except a price rule that says zero, which is shown. After the call
the **actual** cost is recorded (providers that report usage), and an estimate that proves too low is a bug
the test suite catches with recorded responses. Tests never call a real provider; each adapter has recorded
replies (success, failure, slow job, malformed) and a fake server.

## 5. Discovery, health and the Models screen

- A model list can be refreshed from a provider that offers one (as `topslate key test` does for Gemini), but
  **prices are never taken from a live reply**: they come from the data file and its `read_on` date, and a
  model that is live but not in our data is shown as "not priced: cannot be used".
- Each provider has a health check (key present, host reachable, one cheap call such as listing models) shown
  as a dot, never run without a person pressing "Check".
- The Models screen lists providers, their models grouped by capability, price, health and whether a key is
  kept; "Add a provider" is a recipe file from a folder (the same files a community can share, E-later).

## 6. Characters and references

A **character** is data in the project (or the library): a name, the reference images, and notes; a model that
accepts references receives them as inputs. Training a custom model for a character (LoRA) is a separate
capability (`train`) and is not in the first release. Consistency across shots comes from reusing the same
references and seed, which the Generate screen makes one click.

## 7. How it is built, in order, and how each step is tested

| Step | What | Test first |
|---|---|---|
| F1 | Capability types and the model-entry file format; read and check the files at start (every price a decimal, every `read_on` present, no duplicate ids) | a bad file is refused with the line and the reason; a model with no price is "not priced" |
| F2 | The registry: list providers and models by capability; the old fixed slots read from it | every model the program uses today is in the registry and gives the same estimate as before (to the micro-dollar) |
| F3 | The job record and the durable async lifecycle (stand-in provider that takes 3 polls) | the app closed mid-job resumes it; cancel stops polling; a job that fails costs what the entry says it costs |
| F4 | Video, image-edit, lip-sync and upscale capability types with stand-ins that make real files | each stand-in output passes the media helper's probe; a prompt, a first frame and a last frame arrive as inputs |
| F5 | The recipe adapter against a fake server | every rule in section 3 has a test that tries to break it (wrong host, http, oversize, slow, a key in the reply, a result URL on another host) |
| F6 | The door and the Models and Generate screens drawn from the registry | adding a provider by data file only makes it appear and run, shown by a test that adds one |
| F7 | A real provider, one at a time | **only with the owner's yes, a key, a named spend limit and the page its numbers were read from** |

## 8. Open questions for the owner
1. Which provider for the first real video model, and does the owner already hold a key.
2. Whether to allow community recipe files (a recipe is data, but a bad one could point at a hostile host: the
   closed host list limits this, and each recipe is shown to the person before it is added).
3. A monthly spend limit for generation, apart from the project and day caps.
