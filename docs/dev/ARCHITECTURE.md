# Architecture

For: a developer who is about to change the code. It says what the parts are, how a run flows, and
the few rules that hold the parts together. Facts below were read from the code on 2026-11-14
(`Cargo.toml` of each crate, and the crate-level comments). About 21,000 lines of Rust in 17 crates.

## The idea in one paragraph

A video is a **script** (the spec file) plus **generated media** (pictures, voices, word timings,
music). Every paid or slow action is a **job** with a price shown first, a spend cap and a stored
result, so repeating a command pays nothing and an interrupted run picks up where it stopped. Media
and edits live in a **project folder**. One function draws any frame of the project, and the same
function is used for every render. The command line is the front end; an AI agent reaches the same
commands through a small server that can do less than a person can.

## The layers

```
                 topslate-cli            (the `topslate` program: arguments, messages, exit codes)
                     |    \
                     |     topslate-mcp  (what an agent may ask: folder guard, argument checks;
                     |           \      each tool runs the real `topslate` command)
                     v
              topslate-pipeline          (the engine: research, estimate, generate, render)
              /      |       \
   topslate-jobs   topslate-export   topslate-providers      (capabilities behind traits:
   (durable,     (two-pass        gemini, openai,         Gemini, OpenAI-compatible text,
    capped)       encode)         own pictures, stand-in) your own pictures, free stand-ins)
        |        /        \             |
   topslate-store  topslate-render  topslate-audio   topslate-secrets   (Keychain, redaction)
   (project      (frame at a    (mix, loudness)
    folder)       time)
        \            |            /
   topslate-spec   topslate-media   topslate-data        (spec file; FFmpeg helper process; data files)
                       \             |
                        topslate-core                (pure logic: time, scenes, edits, checks)
```

An arrow always points down: a crate uses only the ones below it. `topslate-brand` (the product's
name, from `brand.toml`) is used by the command line, the job log and the Keychain code, and
nothing else may spell the name.

| Crate | What it holds |
|---|---|
| `topslate-core` | Pure project logic. No files, no network, no clock. Exact integer time (`Flicks`), the scene model, the 20 edit commands, each with an inverse, the checks that say a project cannot be rendered yet, caption timing |
| `topslate-spec` | The spec file: parse, write, the two digests (brief and script), approval, the format-version rule. Reads no disk |
| `topslate-data` | Everything that is data, built into the program: export presets, camera moves, caption style, audio levels, render limits, prompts, provider prices and models. Each file is checked when loaded |
| `topslate-store` | A project on disk: `project.db` (SQLite: state, edit history, asset records, jobs and costs, word timings, research), `video.spec.md`, `media/` named by the hash of its bytes, `cache/`, `renders/`, `logs/` |
| `topslate-media` | FFmpeg and ffprobe, run as **separate helper processes** with size and time limits |
| `topslate-render` | The compositor: one function from a project and a time to a frame. CPU, behind a trait so another can replace it |
| `topslate-audio` | The sound: voices and music mixed as a stream, ducking, loudness measured on the whole mix, a limiter for clicks |
| `topslate-export` | Project to finished video: the sound pass, then the frames on at most 4 drawing threads (`data/render.toml`) handed to the encoder in order; one piece per scene, kept and reused; the file is checked before it gets its name |
| `topslate-secrets` | API keys in the macOS Keychain only; a redactor that removes them from anything printed or logged |
| `topslate-providers` | One trait per capability and the implementations: Gemini, OpenAI-compatible text, your own pictures, the free stand-ins. Prices come from `topslate-data` |
| `topslate-jobs` | Every slow or paid action as a durable job: reuse of a finished identical job, spend caps (project, day), per-model call scheduling with a learned limit, retry rules, a log with secrets removed |
| `topslate-pipeline` | The engine: `research`, `estimate`, `generate` (pictures, voices, word timings, music, scene lengths from the voices), `render`, `status` |
| `topslate-policy` | One function, `decide`, that answers allow, ask a person, or refuse for any action, from the autonomy level, the action's declared effects, the spending room, the approval and the standing permissions; the table of what each command does. Pure |
| `topslate-mcp` | The folders an agent may reach, the checks on every argument, the ten tools, running one tool call (`execute`), the protocol wiring (`rmcp`) |
| `topslate-agent` | A model-agnostic tool-calling loop over those ten tools: step limit, model budget, a refusal ends the run, the model can never approve money. The audit log of a run (`AuditLog`) is written before the next step. Model adapters, one per vendor: OpenAI-compatible services (a local server or a cloud service) Gemini and Anthropic exist |
| `topslate-cli` | The `topslate` program, including `topslate chat` (a terminal conversation through the agent loop) |
| `topslate-brand` | The product name, generated at build time from `brand.toml` |

## How one run flows (`topslate run script.video.spec.md`)

1. **Read** the spec (`topslate-spec`); make the project folder if it is not there (`topslate-store`).
2. **Choose providers** (`topslate-cli`): Gemini with the Keychain key, or stand-ins, with your own pictures or another text service replacing one capability each (`topslate-providers`). The provider's model list is asked first, free, so a withdrawn model stops the run before anything is spent.
3. **Estimate** (`topslate-pipeline`): for every picture, voice, word timing and music track still missing, the provider says what the request would cost. Work already done is not counted. The total is shown; without `--approve` the command stops here with exit code 3.
4. **Generate**: each piece of work is a job (`topslate-jobs`). A finished job with the same provider, model, prompt version and request is reused. Otherwise the caps are checked, the call is scheduled (one gate per model; the gate halves its rate after a "slow down" answer), made, and the file it wrote is probed by FFmpeg before it is kept in `media/`. A refusal or bad request is not retried; a network failure or "slow down" is.
5. **Fit**: scene lengths follow the voices (the spec's duration is a target), and the project is edited through commands that can be undone.
6. **Check**: `Engine::problems` lists what stops a render (a missing file, a voice longer than its scene, narration changed since the voice was made, a character no bundled font can draw). `status` and `render` use the same list.
7. **Render** (`topslate-export`): mix the sound and measure it; draw each scene's frames with the one compositor function (`topslate-render`), convert to YUV, give them to the encoder in order, one kept piece per scene; join the pieces with the sound; check length, streams, size and loudness; only then give the file its name. A changed scene remakes its own piece and nothing else.

## Rules that hold it together

- **Time is an integer.** `Flicks` are exact for every supported frame rate and audio sample rate; the only floating-point time is in the spec file and is converted once, at the edge.
- **One frame function.** Preview, thumbnails and export all call the compositor, so they cannot differ.
- **The script is the truth for captions and the project.** The spec file holds the brief and script; the database holds the production. The file is written before the database on a script edit, and opening a project never applies a changed file by itself.
- **Everything outside the process is data, not code.** Model output, research text and imported files are plain text or bytes: never executed, never used as a path. Media made by a provider is probed by the helper process before it is kept.
- **Models, prices, prompts, camera moves and limits are files in `data/`.** Code never spells a model name or a price.
- **Every provider capability has a stand-in** that costs nothing and writes real files, so the whole pipeline is tested without spending.
- **Money has one gate.** An estimate before, a cap during, a ledger after. An agent cannot raise a cap, and its approval is limited by the server it talks to.
- **No `unsafe` code** anywhere (`unsafe_code = "forbid"` in the workspace lints), and clippy warnings fail the check.

## Adding to it

- A provider: [adding-a-provider.md](adding-a-provider.md).
- A command: add it to `crates/topslate-cli/src/args.rs` and `commands/`; `topslate commands --json`, [the command reference](../guide/commands.md) and the skill files check themselves against it.
- A fact that can change (a model, a price, a limit): `data/`, with a parser test that refuses a wrong file.
- Testing: [testing.md](testing.md).

## What this page does not cover

The desktop app, the assistant, the operator, the plugin format and local-model sidecars are planned,
not built (`docs/plan/MASTER-PLAN.md`, Phases D to J), so they are not described here.
