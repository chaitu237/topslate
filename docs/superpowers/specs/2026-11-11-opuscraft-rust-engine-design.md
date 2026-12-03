# Studio (name to be supplied) — Rust Rebuild Design

- **Name:** The final product name will be supplied by the owner. "OpusCraft" is the prototype's name and is used here only when referring to the prototype. Code uses the neutral prefix `studio-`; the display name, bundle identifier, binary name and project-folder extension come from one brand file, so renaming is a one-line change.
- **Decision log:** every call in this document is recorded in [decision-log.md](../../decisions/decision-log.md).

- **Date:** 2026-11-11
- **Status:** Approved by the owner on 2026-11-12, including the competitive-scope revision. Reviewed once by an independent builder before that revision.
- **Competitive research:** [00-feature-map.md](../../research/00-feature-map.md). Research was stopped early at your request: about 26 pages were read in full. The map says which lines rest on that research and which on general knowledge.
- **Source analysed:** the AI Studio export in this folder (React + Node, ~18,000 lines) and its 28 screenshots.

Every choice below is tagged:

- **[Yours]** — something you said.
- **[My call]** — a default I chose because you asked me to plan everything. Overrule any of them.
- Section 16 lists your answers and the calls of mine worth checking.

---

## 1. Intent

**[Yours]** The studio is an engine for content creation: it automates research, generates video, images and audio, checks the direction, and edits the result. It must be rebuilt in Rust, follow product-development standards, and contain what a user would expect from such an engine. It must be planned from high level to low level, considering memory, security, accessibility, ease of use, and the ability to absorb future change.

**Why a rebuild and not a port.** The prototype is wide and shallow. The AI calls are real. Almost everything after them is a label:

| Area | Prototype today |
|---|---|
| Export | Browser canvas recording, WebM only, capped at 12 seconds, no audio |
| Generated video | Never shown on the timeline; only still images with camera moves |
| Your own footage | Cannot be imported |
| Saving | None; a refresh loses the project |
| Publishing | Sets a status to "queued"; nothing uploads |
| Content credentials, loudness | Labels and settings only |
| Local models | A hardcoded list with a toggle |
| Scheduler, agent bridge | Simulated in the browser |
| Existing Rust crate | Does not compile; render and publish stages write placeholder records |

A line-for-line port would reproduce a demo. The rebuild keeps the prototype's good ideas and makes each one real before adding the next.

## 2. Who it is for and the job it does

**[Yours]** This is a product to sell. It makes both vertical shorts (up to about 90 seconds) and landscape videos of 3 to 10 minutes.

**[My call — a guess to correct]** The buyer is a solo creator or a very small team making explainer and documentary videos, who has a topic and a point of view but is not a professional editor.

The job: *"When I have a topic and an angle, I want a publish-ready video with sources I can stand behind, approving each step that costs money, so I can publish regularly without doing the editing by hand."*

Three levels of user, kept from the prototype's blueprint:

1. **Creator** — picks a recipe, types topic and thesis, approves, exports.
2. **Editor** — adjusts cuts, cameras, captions, sound.
3. **Automator** — edits the spec file, schedules runs, drives it from the command line or a coding agent.

## 3. Goals, non-goals, anti-goals

**Goals**

1. One real path from topic to a finished MP4 with picture, voice, music and captions, at full length.
2. Projects that survive restarts, crashes and upgrades.
3. Every paid or slow step shows cost and time first, shows progress, can be cancelled, and resumes after a restart.
4. The same engine drives the desktop app, a command-line tool, and coding agents.
5. New AI models, new providers, new platforms and new effects can be added without touching the core.
6. **[Yours]** It competes with paid and open-source creation tools (Canva, CapCut, OpusClip, Premiere Pro, the ArtCraft family and others): it has what their buyers expect before it is sold, done in its own style, and it keeps absorbing what comes next (section 5a).

**Non-goals for the first release [My call]**

- A hosted web service, team collaboration, shared projects.
- Selling AI usage ourselves. In the first release each customer uses their own provider API key (section 7.12).
- Running AI models locally on the machine (the seam is built; the models come later).
- Windows and Linux builds (the code stays portable; only macOS is packaged and tested first).
- Rebuilding a full professional editor (multicam, nested sequences, colour management, HDR, plug-ins). The studio's editor aims to be credible to a creator and comfortable for an editor; beyond that it hands off through export formats (section 5a).
- The 3D soundstage, the n8n/Zapier importer, the monetisation "swarm", the ArtCraft bridge, the Remotion export, the 7-dimension model radar. See section 14.

**Anti-goals — these make it a failure even if it runs**

- A screen that claims something the engine did not do (a "published" badge with no upload, a "signed" badge with no signature).
- Losing a user's work.
- Spending the user's money without an estimate and an approval.
- An API key appearing in a project file, a log, an export, or a crash report.
- Preview and export that look different from each other.
- A feature that only works with a mouse.

## 4. Product shape

**[Yours] A desktop app for the Mac, written entirely in Rust, interface included.**

- The engine is a set of Rust libraries with no dependency on any interface.
- Three front ends call the same engine API: the desktop app, a command-line tool, and an MCP server for coding agents.
- **[My call]** The interface is written in Rust with **Dioxus**, using its desktop renderer. Reasons:
  - All code in the product is Rust. There is no JavaScript, TypeScript or Node anywhere in what ships.
  - Interface code runs natively and calls the engine as ordinary Rust functions, with no translation layer between them.
  - Dioxus draws through the Mac's built-in web view. That is what gives real screen-reader, keyboard and text-scaling support, which the Rust toolkits that draw every pixel themselves (egui, Slint, iced) do not yet match.
  - The prototype's style sheets carry over, so its nine thousand lines of screens are rewritten into Rust one for one and keep their look.
- **To confirm when you approve:** "all Rust" here means every line we write is Rust, while the operating system's web view does the drawing. If you want no web view at all, the alternative is Slint; it costs accessibility and a full restyle. The engine does not change either way.
- A hosted web product is not planned. If it is wanted later, the engine libraries are reused behind a server.

Why local-first: source footage and renders are large; API keys stay on the user's machine; rendering uses the machine's own hardware encoder; nothing has to be hosted or paid for to run it.

## 5. What carries over from the prototype

| Keep | How |
|---|---|
| Integer time unit ("flicks", 705,600,000 per second) | Core time type; no floating-point time anywhere in the engine |
| `video.spec.md` as the source of truth, with a content digest and approval record | Ported; the existing Rust `spec.rs` is the starting point |
| Recipes (`app.json`) and their schema | Ported as data files |
| Timeline operations: split, trim, roll, ripple delete, move, markers | Reimplemented in Rust with the same behaviour; the 19 TypeScript tests become the first Rust tests |
| Six camera framings, caption styles, colour looks, motion presets | Become data in a registry, not code |
| Caption, subtitle, audio-description and study-guide exports | Ported |
| OTIO, FCPXML, EDL interchange | Ported |
| Review gates and the five-stage pipeline | Ported; stages now run real jobs |
| Optimistic revision check for agent edits | Kept |
| Look and layout of the six workspaces | Kept; screens rewritten in Rust, style sheets reused, reorganised around a guided flow (section 9) |

## 5a. Competitive scope

The full map, feature by feature with tiers, is in [00-feature-map.md](../../research/00-feature-map.md). This section states what it means for the product.

**The studio's own style.** Every borrowed feature is reshaped by seven rules:

1. The video has a written brief (the spec file).
2. Money is quoted and approved before it is spent, and logged after.
3. Nothing on screen is invented: reasons, not ratings.
4. Your files stay yours: local projects, no watermark, no monthly credits, your own AI key.
5. Everything a mouse can do, a keyboard and an agent can do.
6. Recipes, not just templates: a recipe carries the whole method.
7. It hands off cleanly to tools that do what it does not.

**What competing adds to the first sellable release (Tier 1 and the chosen Tier 2 items):**

| Pillar | Answers | What it is here |
|---|---|---|
| Recipes and brand kit | Canva templates and brand kit | A recipe library and a brand file (logo, colours, fonts, intro/outro, caption style) applied across a series |
| Stock and supporting footage | Canva, CapCut libraries | Free stock services through the user's key; suggestions per scene that the user accepts; licence recorded per asset |
| A real editor | CapCut, Premiere basics | Multi-track, the standard trim tools and keys, transitions, simple keyframes, speed, titles, looks and scopes |
| Edit by transcript | Descript, Premiere | Delete words to cut picture and sound; one action to propose filler and silence cuts |
| Animated captions | CapCut, Submagic | Caption styles as data, word-timed from the final voice track, contrast measured |
| Motion graphics | After Effects, Remotion | Motion templates as data, fed by numbers in the spec, drawn by the studio's own compositor |
| Long video to shorts | OpusClip | A second way in: import, transcribe, propose clips with stated reasons, reframe to vertical, caption, batch export. No invented "virality score" |
| Titles, thumbnails, deliverable pack | OpusClip, Canva | Drafts generated beside the video; one folder with video, captions, thumbnail, description, sources and cost |
| Pre-publish checks | — (our own) | Length limits, safe zones, captions, AI disclosure, originality prompts drawn from platform rules |
| Agents | Resolve's agent server, Remotion skills | Command line, agent server, and a skills pack that ships with the app |

**Reached by hand-off, not rebuilt:** multicam, nested sequences, colour management and HDR, plug-ins, advanced compositing. The studio exports OTIO, FCPXML and EDL; later it can send a project to DaVinci Resolve through Resolve's own agent server.

**After the first sale (Tier 3):** avatars and lip-sync, dubbing, voice cloning with consent, masks and tracking, speed ramps and curve editor, beat sync, more platforms, analytics, review and comments, scene staging in 3D as a control for generation, local models.

**Not taken from anyone:** invented scores, lead scraping, cold outreach, and anything else that is not making a video.

## 6. Architecture

One Cargo workspace. Dependencies point downward only; nothing below `studio-api` knows which front end is calling.

```
studio-desktop (Dioxus)            studio-cli   studio-mcp
            \                    |        /
                     studio-api   (commands, queries, events)
   ┌────────┬──────────┬─────────┬──────────┬──────────┐
studio-pipeline studio-jobs  studio-export studio-publish studio-providers studio-secrets
   └────────┴────┬─────┴────┬────┴──────────┘
             studio-render   studio-audio   studio-media
                   └────────┬───────────┘
                 studio-store        studio-spec
                        └── studio-core ──┘
```

| Crate | Responsibility | Depends on outside world? |
|---|---|---|
| `studio-core` | Project, sequence, track, clip, asset reference, marker; time type; edit commands; validation rules | No. Pure logic. |
| `studio-spec` | Parse, write and digest `video.spec.md`; recipes; schema versions | No |
| `studio-store` | Project folder on disk: SQLite database, content-addressed media, snapshots, migrations, autosave | Disk |
| `studio-media` | Probe, decode, thumbnails, waveforms, low-resolution proxies | FFmpeg |
| `studio-render` | The compositor: one function from (project, time) to a frame | No |
| `studio-audio` | Mixing, ducking, loudness measurement and normalisation | No |
| `studio-export` | MP4 encode and mux, platform presets, captions, interchange files, provenance | FFmpeg |
| `studio-providers` | AI capabilities behind traits; Gemini first | Network |
| `studio-jobs` | Durable job queue: states, retries, cancel, progress, spend guard | Disk |
| `studio-pipeline` | The staged lifecycle with human gates, digest invalidation, schedule | No (calls jobs) |
| `studio-library` | Everything that is data: recipes, brand kits, caption styles, transitions, looks, motion templates, platform presets, prompt templates; loading, validation, versioning | Disk |
| `studio-analyze` | Understanding media: transcripts and word timing, filler and silence detection, shot detection, finding clip candidates with reasons, face and subject position for reframing | Calls providers; on-device detection |
| `studio-publish` | Upload to platforms behind a trait; YouTube first | Network |
| `studio-secrets` | macOS Keychain storage; redaction | OS keychain |
| `studio-api` | The single application API: typed commands, queries, event stream | No |
| `studio-desktop` | The Mac app: screens, keyboard handling, preview surface | — |
| `studio-license` | Licence verification, trial state, update check | Network (optional) |
| `studio-cli` | Headless binary | — |
| `studio-mcp` | Local MCP server over standard input/output | — |

**Seams that absorb change.** Each is a Rust trait with one real implementation and one fake for tests:

| Seam | First implementation | Future |
|---|---|---|
| `Researcher`, `TextGenerator`, `ImageGenerator`, `VideoGenerator`, `SpeechSynthesizer`, `Transcriber`, `MusicGenerator` | Gemini over HTTPS | Other cloud providers; local models |
| `Publisher` | YouTube | Instagram, X, TikTok, file drop |
| `MediaBackend` | FFmpeg as a separate process | Linked libraries, GStreamer |
| `Compositor` | CPU | GPU |
| `ProjectStore` | SQLite + folder | Remote store for a hosted product |
| `SecretStore` | macOS Keychain | Other platforms' stores |

**Things that are data, not code**, so they change without a release: model names and prices, recipes, camera framings, caption styles, colour looks, motion presets, platform export presets, prompt templates.

**Versioning.** The project database, the spec file, recipes and the engine API each carry a version number. Opening an older project runs migrations forward and keeps a backup of the original. A project from a newer version is refused with a clear message, never half-opened.

## 7. The parts in detail

### 7.1 Core model (`studio-core`)

- `Flicks(i64)` newtype. Conversions to frames and audio samples are exact for 24/25/30/48/50/60 fps and 44.1/48 kHz.
- A project has one or more sequences. A sequence has an ordered list of tracks. **[My call]** Track kinds: video, audio, caption, marker. The prototype's single picture track becomes "video track 1"; more tracks are allowed from day one in the model even if the first interface shows few.
- A clip references an asset by content hash plus an in-point, out-point, timeline position and a list of effect settings. Clips never embed media.
- **[My call, from the reviewer's question]** A **scene** is a first-class group. Its picture, voice and caption clips are linked: splitting, moving, trimming or deleting a scene acts on all of them together, and the scene track stays contiguous with no gaps, exactly as in the prototype. This is what the ported tests check. Clips on other tracks (music, extra footage, overlays) are independent of scenes. Unlinking a scene's parts is a later, advanced action.
- **[My call]** A scene's length is set by its voiceover: the synthesized audio's duration plus a short pad. The spec's `duration_sec` is a target used for storyboard pacing and cost estimates, and a minimum for scenes with no narration.
- **[My call]** The vertical version is the same sequence rendered again with a per-scene focus point for cropping and with caption positions moved into the vertical safe zone. It is not a second edit and does not generate new pictures. A separately cut short is later work.
- Every edit is a command value (`SplitClip`, `TrimClip`, `MoveClip`, …). Applying a command returns the new state and its inverse. Undo and redo replay inverses; history is stored as commands, not copies of the project.
- Validation is a function over a project that returns a list of typed problems (overlap, missing asset, caption outside safe zone, narration too fast to read). The interface shows them; the pipeline blocks on the serious ones.

### 7.2 Project storage (`studio-store`)

A project is a folder:

```
MyVideo.studioproj/
  project.db        SQLite: project state, command history, jobs, snapshots, costs
  video.spec.md     human-editable source of truth
  media/ab/cd…      assets stored once, named by SHA-256
  cache/            thumbnails, waveforms, proxies (safe to delete)
  renders/          finished exports
  logs/             per-job logs
```

- Writes use SQLite write-ahead logging. Each command is committed as it is applied, so a crash loses at most the command in flight.
- Named snapshots (the prototype's "versions") are rows pointing at a history position, with the same diff summary the prototype shows.
- Imported media is copied or linked into `media/` at the user's choice; either way it is hashed.

### 7.2a Spec file and database: which one rules **[My call, from the reviewer's question]**

The two hold different things and neither duplicates the other.

- **`video.spec.md` is the brief and the script.** Title, thesis, recipe, schedule, render settings, target platforms, the scene list (title, narration, camera, style, callout, target duration), and the approval record. It is what a person or an agent reads and edits.
- **`project.db` is the production.** Assets, research results and sources, prompts, the timeline with every fine adjustment, command history, jobs, costs, snapshots.

How they stay in step:

- The spec has two digests. The **brief digest** covers topic, thesis and recipe; changing it invalidates research. The **script digest** covers the scene list and render settings; changing it invalidates the approval and everything after it. Recording an approval changes neither.
- Research reads the brief, stores sources and prompts in the database, and writes the proposed scenes into the spec. The script digest is taken after that write, so research does not invalidate itself.
- An edit in the app that changes a script field (narration, scene order, camera, target duration) is written back to the spec in the same commit, and so correctly re-opens the approval.
- A fine edit (a trim of a few frames, a colour tweak, a gain change) lives only in the database. It is covered by the timeline review gate, which is tied to the project revision, not the spec digest.
- A hand edit to the spec file is detected, validated, and applied as one `ApplySpec` command in the history. It can be undone like any other edit. An invalid spec is reported and not applied.

### 7.3 Media (`studio-media`)

- **[My call]** FFmpeg and ffprobe run as separate bundled processes, not linked libraries. Reasons: a corrupt file can crash the helper without taking down the app; memory used for decoding is released when the helper exits; licensing is simpler.
- **[My call]** H.264 is encoded with Apple's VideoToolbox through an LGPL build of FFmpeg, which avoids GPL components. AAC audio.
- Every import is probed first with a time and size limit. Unsupported or damaged files are rejected with a plain reason.
- Thumbnails, waveforms and half-resolution proxies are generated as background jobs and cached on disk.

### 7.4 Rendering (`studio-render`)

- One compositor, one function: given the project and a time, produce a frame. Preview, scrubbing, thumbnails and export all call it. This is the rule that prevents preview and export drifting apart.
- Layers per frame, bottom to top: picture (still or video frame) with camera transform, colour look, motion graphics, data callout, captions with contrast scrim, safe-zone guides (preview only).
- **[My call]** First implementation composites on the CPU (`tiny-skia` for drawing, `cosmic-text` for text shaping, including Indic scripts and emoji). A GPU implementation can replace it later behind the `Compositor` trait.
- Output dimensions are always even numbers.
- Deterministic: the same project and assets give the same pixels. Tested with stored reference frames.

**Risk to settle first (spike 1).** How preview frames reach the interface. Two candidates: the engine streams frames into the interface's web view, or the preview is drawn on a native graphics surface placed inside the window. Requirement either way: a single compositor source, and at least 24 frames per second at 960×540 on an Apple M4. A two-day throwaway spike decides, and also confirms that Dioxus handles a screen as dense as the timeline.

### 7.5 Audio (`studio-audio`)

- Tracks: voiceover, music, effects. Per-clip gain and fades.
- Automatic ducking of music under voice.
- Loudness measured to the EBU R128 standard and normalised to the project target (−14, −16 or −23 LUFS). The export reports the measured value; the interface shows the measurement, not the setting.
- Voice/picture offset ("J-cut") is kept from the prototype.

### 7.6 AI providers (`studio-providers`)

- Each capability is a trait with: `estimate(request) → cost and time`, `run(request) → asset or text`, and a declared list of supported options.
- Results that are media are written straight to disk as assets. No media travels as base64 inside project state, as it does in the prototype.
- Model names, prices and limits live in a provider file that can be updated without a release. At start-up the engine checks the configured names against the provider's own model list and warns about any that no longer exist. The prototype hardcodes model names in the server; this must not carry over.
- Structured outputs are parsed against a schema and rejected if they do not fit. Model text is never executed and never used as a file path.
- Research results keep their source links; a claim without a source is marked as unsourced in the interface.
- Every call records provider, model, cost, duration and the prompt version in the project database, so a result can be reproduced and a bill explained.

**What the research established about Gemini (official documentation, read 2026-11-11):**

- All seven model names used by the prototype exist and are current. `lyria-3-pro-preview` is a previous generation; the provider file uses `lyria-3.5` for full tracks.
- Video clips are at most 15 seconds, 16:9 or 9:16 only, with up to six reference images and first-and-last-frame control, no seed. The video interface therefore models: task (text, image, reference, edit, extend), duration, resolution, aspect, reference images, first and last frame, and delivery by polling. Longer scenes are several clips.
- Speech returns no word timings; transcription does. Captions are timed by transcribing the finished voice track. Word-timed transcription is limited to 30 minutes per file, so long audio is transcribed in pieces and stitched.
- Sampling controls (temperature and similar) are deprecated; the interfaces do not require them.
- Indicative cost at current prices: a 60-second short from generated stills is about $0.40–$0.60; using generated video throughout adds about $4.20.

**A second route, earlier [My call].** In four months two model families were withdrawn from the Gemini API and another vendor's video API was shut down. Depending on one provider is a proven risk. Right after the desktop app works, the studio adds one aggregator that reaches many image and video models through a single integration. Which aggregator is chosen then, by reading its current documentation and terms.

### 7.7 Jobs (`studio-jobs`)

Every slow or paid action is a job: research, each generation, proxy building, render, upload.

- States: queued, running, waiting for approval, succeeded, failed, cancelled.
- Stored in the project database; on restart, running jobs are resumed or retried.
- Retries with backoff on network errors and rate limits; no retry on rejected content or bad input.
- An idempotency key per job prevents paying twice for the same request.
- A per-project and per-day spend cap. A job that would exceed it stops and asks.
- Concurrency limits per provider and for local CPU work.
- Progress is published as events; the interface and the command line both subscribe.

### 7.8 Pipeline (`studio-pipeline`)

The prototype's five stages, now real: schedule trigger → research → human approval → render → publish.

- A stage completes only when its jobs complete.
- Changing the creative part of the spec invalidates research and everything after it; recording an approval does not. This behaviour and its tests already exist in the prototype and are ported.
- The four review gates (research, direction, timeline, publish) are approval jobs. Publishing can never run without the last one.
- A scheduled run that reaches a gate waits and notifies; it never publishes unattended **[My call]**.
- The existing crate's compile error is fixed as part of the port.
- **[My call, from the reviewer's question; revisit when phase 5 starts]** A schedule belongs to a **series**: a recipe plus a queue of topics the user fills in. Each run takes the next topic and creates a new project folder. An empty queue means the run is skipped and the user is told. Schedules fire only while the app, or a small background helper started at login, is running.

### 7.9 Export and provenance (`studio-export`)

- MP4 (H.264 + AAC) at full length, with presets: 1920×1080 and 3840×2160 landscape, 1080×1920 vertical. **[My call]**
- Captions as separate SRT/VTT files and optionally burned in. Audio-description track file.
- Interchange: OTIO, FCPXML, EDL.
- **Provenance.** The export embeds a content-credentials manifest listing which assets were AI-generated and by which model. **[My call]** Until the user supplies a signing certificate, the manifest is marked as self-signed and the interface says exactly that. No "C2PA signed" badge without a real signature.
- An export is checked after writing (duration, streams, loudness) and the check result is shown.

### 7.10 Publishing (`studio-publish`)

- **[My call]** YouTube first: sign-in through the system browser, resumable upload, title/description/tags/visibility/schedule, captions upload, and the platform's "altered or synthetic content" disclosure set from the project's provenance.
- Instagram and X come after; both have account and API-tier requirements that need checking before any promise is made.
- Upload status in the interface always reflects the platform's response.

### 7.11 Front ends

- **`studio-api`** exposes typed commands ("apply this edit", "start this job"), queries ("give me the timeline"), and an event stream ("job 12 is at 40%"). Every command carries the project revision it was based on; a stale revision is rejected, so an agent cannot overwrite a human's edit.
- **`studio-cli`**: `studio new`, `research`, `generate`, `render`, `publish`, `run` (whole pipeline), `status`. Output as text or JSON.
- **`studio-mcp`**: local only, over standard input/output. Tools that read and edit are available; tools that spend money or publish create an approval request in the app and wait.

- **`studio-desktop`**: the Dioxus app. It holds no project state of its own; it renders what queries return and sends commands.

### 7.12 Selling it **[My calls, because you chose "a product to sell"]**

- **Who pays for AI.** In the first release each customer adds their own Gemini API key and pays the provider directly. Selling bundled AI credits would need our own server, metering and fraud handling; it is parked until the product has buyers.
- **What is sold.** A licence for the app, bought through a merchant-of-record service that handles payment and tax. The app verifies a signed licence file offline, with an occasional online re-check that never locks a paying user out when offline.
- **Trial.** A time-limited trial with everything enabled, so the first video can be made before paying.
- **Distribution.** Direct download from a website as a signed and notarised Mac app with signed automatic updates. Not the Mac App Store at first, because the bundled FFmpeg helper and free access to project folders fit poorly with its sandbox.
- **What a paying customer needs on day one.** An installer, first-run guidance, a user guide, a way to send diagnostics, a privacy policy and licence terms, and opt-in crash reports with secrets removed.
- **Checks that need a qualified person, not me, before the first sale:** patent licensing for H.264 and AAC when shipping an encoder path; each AI provider's terms for commercial use of generated media; whether the name "OpusCraft" is free to use next to existing products with "Opus" in their names.

## 8. Cross-cutting requirements

### 8.1 Memory

Baseline machine: Apple M4, 16 GB.

- Video is decoded as a stream. No whole file is ever held in memory.
- One frame cache with a byte budget (default 512 MB, configurable), least-recently-used eviction.
- Preview uses half-resolution proxies; export uses originals.
- Render-to-encoder uses a bounded queue, so a slow encoder slows the compositor and memory stays flat.
- Undo history is commands, not project copies (the prototype keeps 25 full copies).
- Assets are on disk and referenced by hash; the interface receives file handles or small previews, never large blobs.
- **[My call] Targets:** idle under 300 MB; editing a 10-minute project under 1 GB; exporting 1080p under 1.5 GB. Measured in an automated test.
- The model-residency scheduling idea from the prototype (load one model at a time, stay under 85% of graphics memory) is kept on paper for when local models arrive.

### 8.2 Security and privacy

- API keys and platform tokens live only in the macOS Keychain. They are never written to the project, logs, exports or diagnostics. Logs pass through a redaction filter, with a test that fails if a known secret pattern appears.
- The web view shows only the app's own bundled screens. It loads no remote pages, runs no downloaded scripts, and has a strict content security policy. Text from research, models and imported files is always inserted as text, never as markup.
- All file access goes through the project folder or a location the user picked in a system dialog. The prototype has two endpoints that read and write disk paths taken from the request; nothing like that is carried over.
- Imported media and downloaded results are treated as untrusted: probed in a helper process with limits.
- Web research text and model output are data. They cannot trigger tools, change settings, or spend money.
- The MCP server is local only; spending and publishing need an in-app approval.
- Outbound network calls go only to configured provider and platform hosts.
- Dependencies: locked versions, automated licence and vulnerability checks on every build.
- No analytics or telemetry leaves the machine by default. Crash reports are opt-in and redacted. **[My call]**
- Platform sign-in uses the system browser with PKCE; the app never sees the user's password.
- Builds are signed and notarised. Updates are signed and verified before they install. Licence files are signed and checked with a public key built into the app.

### 8.3 Accessibility

For the app (target: WCAG 2.2 level AA):

- Everything works from the keyboard, including the timeline: arrow keys move between clips, modified arrows nudge and trim, and the prototype's transport keys are kept.
- Visible focus everywhere; logical focus order; no keyboard traps in dialogs.
- Screen-reader names for every control; job progress and errors announced through live regions; the timeline exposed as a list of clips with position and duration.
- State is never shown by colour alone.
- Reduced-motion setting respected in the interface and offered for preview.
- Text scales to 200% without loss; contrast at least 4.5:1.
- Automated accessibility checks on every screen in the build, plus a manual screen-reader pass per release.

For the videos it makes:

- Captions are produced for every export.
- Caption contrast is measured against the picture and a scrim is added when needed.
- Narration reading-rate check carried over from the prototype.
- Audio-description track export carried over.

### 8.4 Ease of use

- **First run:** add an API key (with a link and a test button) → choose a recipe → type topic and thesis → see a storyboard. A sample project is offered, not forced.
- One obvious next action on every screen.
- Before any paid step: estimated cost and time. After: actual cost.
- Every long task: progress, cancel, and it survives a restart.
- Autosave always; no save button. Undo for every edit.
- Errors say what happened and what to do next, in plain words, with the technical detail one click away.
- Advanced panels (spec editor, pipeline, agents) are present but out of the default path.

### 8.5 Reliability

- A crash loses at most the edit in flight.
- Jobs resume.
- An interrupted export leaves no half-written file under the final name.
- Opening a project never modifies it until the user edits.

### 8.6 Performance targets **[My call]**

| Measure | Target on Apple M4, 16 GB |
|---|---|
| App start to usable | under 2 s |
| An edit applied and shown | under 50 ms |
| Preview | 24 fps at 960×540 |
| Export 1080p, stills + captions + audio | faster than real time |
| Scrub to a new position | frame shown under 150 ms |

### 8.7 Observability

- Structured logs per job, stored in the project.
- A "copy diagnostics" action that bundles versions, recent logs and job states with secrets removed.

### 8.8 Legal and compliance

- Each asset records where it came from: imported, or generated by which provider and model, and under what licence terms.
- AI-content disclosure is set on upload from that record.
- FFmpeg is shipped as an LGPL build with its licence notice.
- Third-party licence list generated at build time.

## 9. Interface structure

The six prototype tabs are regrouped around the path a creator actually walks **[My call]**:

| Step | Screen | From prototype |
|---|---|---|
| 1 | **Story** — topic, thesis, research, sources, storyboard | Story |
| 2 | **Assets** — generate or import pictures, video, voice, music per scene; media library | AI Lab, plus new import |
| 3 | **Direct** — camera framing per scene, with scoring | Director |
| 4 | **Edit** — timeline, captions, sound, colour | Editor |
| 5 | **Review & Export** — checks, gates, export, publish | Export dialog, Automate › Publishing |
| — | **Automation** (advanced) — spec file, pipeline, schedule, agents | Automate |
| start | **New video** — choose a way in: from a topic, from a document or link, or from a long video to cut into shorts; a short guided intake proposes a recipe | new |
| — | **Repurpose** — transcript, proposed clips with reasons, reframing, batch export | new |
| — | **Library** — recipes, brand kit, caption styles, looks, motion templates, stock | new |
| — | **Settings** — keys, providers and models, spend caps, storage, accessibility | Models (simplified) |
| always | **Jobs panel** — everything running, queued, failed, with costs | new |
| always | **Assistant** — chat that advises (phase 2) and later proposes edits as commands the user accepts (phase 5) | Studio Chat |

## 10. Quality and process

- **Tests.** Unit tests for all core logic; property tests for timeline commands (any sequence of edits keeps the timeline valid, and undo returns exactly to the start); reference-frame tests for the compositor; pipeline tests using fake providers; an end-to-end test that runs the command-line tool and inspects the resulting MP4.
- **Every change must pass:** formatting, lints with warnings as errors, all tests, licence and vulnerability checks, interface accessibility checks.
- **Decisions** are recorded as short dated notes in `docs/decisions/`.
- **Releases** use semantic versions and a changelog.
- **Definition of done for a feature:** works from the keyboard, has tests, shows real state, handles failure and cancel, documented in the user guide, no new warnings.
- **Each phase** ends with something a person can use and a written check against its exit criteria.

## 11. Phases

This is several projects. They are built in this order; each gets its own detailed plan when it starts.

| Phase | Delivers | Exit criteria |
|---|---|---|
| **0. Foundations** | Workspace, build checks, `studio-core`, `studio-spec`, `studio-store`, `studio-secrets`. Spike 1 (preview path). Spike 2 (bundling FFmpeg). | Prototype's core tests pass in Rust; a project can be created, edited by commands, closed, reopened; undo works across restart. |
| **1. Headless end-to-end** | `studio-providers` (Gemini), `studio-jobs`, `studio-media`, `studio-render`, `studio-audio`, `studio-export`, `studio-cli`. | One command turns a spec file into a 60 to 90 second 1080p MP4, landscape and vertical, with pictures, camera moves, voiceover, music, captions and measured loudness. The same command on a 10-minute spec with stand-in providers finishes within the memory targets. |
| **2. Desktop app** | `studio-desktop` in Dioxus, `studio-api`, Story / Assets / Edit / Review & Export screens on the real engine, jobs panel, settings, first-run, advisory assistant. | A new user goes from install to an exported video without the command line; passes keyboard-only and screen-reader checks. |
| **3. A real editor** | Import footage, generated video on the timeline, multiple tracks, standard trim tools and keys, transitions, simple keyframes, speed, titles, waveforms, ducking, proxies. `studio-library` with recipes, brand kit, caption styles, looks. Animated captions. Stock through the user's key. Second AI route through one aggregator. | A 10-minute mixed project edits and exports within the memory and speed targets; a brand kit changes the look of a whole series; the same scene can be generated through either AI route. |
| **4. Edit by words, and long to short** | `studio-analyze`: edit by transcript, filler and silence cuts, shot detection, clip candidates with reasons, reframing with on-device face detection. Motion templates. Voice clean-up. Titles, thumbnails, deliverable pack. | A one-hour import yields accepted vertical clips with captions in one sitting; deleting a sentence in the transcript cuts picture and sound correctly. |
| **5. Automation** | `studio-pipeline` with gates and schedule, series and topic queue, `studio-mcp`, the agent skills pack, Automation screen, Direct screen with scoring. | A scheduled run reaches the approval gate unattended and finishes after approval; an agent edit with a stale revision is refused; an agent using only the skills pack produces a valid spec. |
| **6. Publishing and provenance** | `studio-publish` (YouTube), content calendar, pre-publish checks, content-credentials manifest, disclosure flags. | A video uploads to a real channel with captions, thumbnail and disclosure; status matches the platform; a video that breaks a platform limit is stopped before upload with the reason. |
| **7. Ready to sell** | `studio-license`, trial, signed and notarised build, signed updates, user guide, diagnostics, privacy policy and terms, the outside checks in 7.12. | A stranger can download, install, try, buy and make a video with no help from us. |
| **8. After the first sale** | Tier 3 of the feature map, by demand: more platforms, avatars, dubbing, voice cloning with consent, masks and tracking, beat sync, review and comments, send-to-Resolve, 3D scene staging, local models, bundled AI credits. | Per item. |

The riskiest assumption is not technical: it is that the output (generated stills with camera moves, a synthetic voice, captions) is good enough that someone publishes it. Phase 1 exists to put a real, full-length video in front of you as early as possible so that can be judged before the interface is built.

## 12. Left to the builder

- Exact crate versions and minor library choices, verified at plan time.
- Database table layout, within the rules in 7.2.
- Internal module layout inside each crate.
- The exact command, query and event types in `studio-api`, within the rules in 7.11.
- Visual detail of new screens, following the prototype's existing style.
- The outcome of the two spikes, recorded as decision notes.

## 13. Constraints

- **[Yours]** Rust.
- Build on what exists: the prototype's ideas, spec format, tests and screens.
- Baseline machine: Apple M4, 16 GB. Rust 1.98 and FFmpeg are already installed.
- **[Yours]** A Gemini API key is available, with about $20 to spend on test generations while building. You add the key to the Keychain yourself; it is never typed into a chat, a file or a command. Tests use stand-in providers and cost nothing. Video generation, the most expensive call, is used sparingly within that budget.

## 14. Parked, with reasons **[My call]**

| Item | Why parked |
|---|---|
| 3D soundstage | As built, it is tied to one demo subject. The idea behind it (a staged scene steering the model, as ArtCraft does) is real and returns in phase 8 as scene staging |
| n8n / Zapier workflow importer | No real execution behind it; not part of making a video |
| Monetisation swarm (partner pitches, affiliate blocks, "retention scores") | Scores are invented numbers; conflicts with the rule against unbacked claims |
| ArtCraft bridge, Remotion export | Outputs for tools that are not part of this product. The prototype's `SKILL.md` export is not parked: it becomes the agent skills pack in phase 5 |
| 7-dimension model radar and hardware tiers | Replaced by a plain providers-and-models settings page until local models exist |
| Local model inference | Real work with real hardware limits; the seam is ready for it |

## 15. Assumptions to test

| Assumption | How it is tested | When |
|---|---|---|
| Output quality is publishable | Watch the Phase 1 video | End of phase 1 |
| Creators will pay for this when they must also bring their own AI key | Put the phase 2 build in front of five creators who are not you; ask for payment, not opinions | End of phase 2, before phase 7 work |
| Dioxus can carry a dense, keyboard-driven timeline | Spike 1 | Phase 0 |
| One compositor can serve a smooth preview in a web view | Spike 1 | Phase 0 |
| A bundled LGPL FFmpeg with VideoToolbox covers the needed formats | Spike 2 | Phase 0 |
| Gemini's current models and prices match what the prototype assumes | Query the provider's model list with a real key | Start of phase 1 |
| YouTube's upload API allows this for a personal project without a long review | Read current policy, test upload to a private video | Before phase 6 |

## 16. Decisions and what is left to confirm

**Answered by you on 2026-11-11**

| Question | Your answer |
|---|---|
| Where it runs and how much is Rust | Mac app, all Rust, interface included |
| Who it is for | A product to sell |
| Video length | Both: shorts up to about 90 seconds and landscape 3 to 10 minutes |
| Key and budget while building | Gemini key, about $20 |

**Calls I made that you should check while reading**

1. Dioxus for the interface, drawn by the Mac's web view (section 4).
2. Customers bring their own AI key in the first release; no bundled credits (7.12).
3. Sold as a licence through a merchant of record, direct download, not the Mac App Store (7.12).
4. Gemini is the only provider at first.
5. The parked list (section 14).
6. Spec file holds the brief and script; the database holds the production (7.2a).
7. Voiceover length sets scene length; vertical is a reframed render of the same edit (7.1).
8. Scheduled runs never publish without approval and draw topics from a queue (7.8).
9. Phase order, with "ready to sell" after publishing (section 11).
10. The competitive tiers: what is needed before selling, what waits, what is handed off (section 5a and the feature map).
11. A second AI route through an aggregator in phase 3, earlier than first planned (7.6).
12. No invented scores anywhere, including for clip selection (5a).
13. Professional-editor parity by hand-off, not by rebuilding (5a).

**Added on 2026-11-12 from your instructions**

| Instruction | Where it landed |
|---|---|
| The name will come later | Placeholder name; one brand file (top of this document, decision D-040) |
| Note down every call | [decision-log.md](../../decisions/decision-log.md) |
| Compete with Canva, CapCut, OpusClip, Premiere, ArtCraft and others, in our own style | Section 5a, phases 3 to 8, the feature map |
| Take what fits from the linked YouTube video | Feature map, last section: the spend gate, second fact-check, guided intake, thumbnails and deliverable pack are in; lead scraping and outreach are out |
| Research stopped | The map records what was and was not read, and what remains open |
