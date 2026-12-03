# Decision Log

Every significant choice made for the rebuild, who made it, why, and what was turned down. Newest entries go at the bottom. A decision is changed by adding a new entry that replaces it, never by editing history.

**Status values:** `Owner` = decided by the product owner. `Proposed` = my call, awaiting the owner's approval of the design. `Accepted` = my call, approved. `Replaced by D-nnn`.

Design document: [2026-11-11-opuscraft-rust-engine-design.md](../superpowers/specs/2026-11-11-opuscraft-rust-engine-design.md)

---

## Owner decisions

| ID | Date | Decision | Notes |
|---|---|---|---|
| D-001 | 2026-11-11 | Rebuild the studio in Rust | From the original request |
| D-002 | 2026-11-11 | Mac desktop app, all Rust, interface included | Chosen over "Rust engine with existing web screens" and "hosted web product" |
| D-003 | 2026-11-11 | It is a product to sell | Chosen over "just me" and "free for other creators" |
| D-004 | 2026-11-11 | Makes both vertical shorts (to ~90 s) and landscape videos (3–10 min) | |
| D-005 | 2026-11-11 | Development may spend about $20 on a Gemini key the owner supplies | |
| D-006 | 2026-11-11 | The product name will be supplied later; "OpusCraft" is not final | See D-040 |
| D-007 | 2026-11-11 | The product must compete with open-source and paid creation tools (Canva, CapCut, OpusClip, Premiere Pro, ArtCraft tools and others), absorbing their features in its own style, and stay able to absorb what comes next | Research in `docs/research/`; scope consequences in D-041 onward |
| D-008 | 2026-11-11 | Every call I make is written down for review | This file |

## Product and scope

| ID | Decision | Why | Turned down | Status |
|---|---|---|---|---|
| D-010 | Rebuild depth-first: one real path from topic to finished MP4 before any breadth | The prototype is wide and shallow; its render, save and publish are labels. A port would reproduce a demo | Porting all six tabs at once | Accepted |
| D-011 | Buyer is a solo creator or very small team making explainer and documentary videos who is not a professional editor | Matches the prototype's recipes and output. A guess | Agencies, enterprises, professional editors as first buyer | Accepted |
| D-012 | Three user levels: Creator, Editor, Automator | Kept from the prototype's blueprint; lets simple and advanced use coexist | One level for everyone | Accepted |
| D-013 | No screen may claim what the engine did not do | The prototype shows "queued", "signed" and scores that nothing backs. A paid product cannot | Keeping decorative status | Accepted |
| D-014 | First release is single-user, local. No hosted service, teams or shared projects | Keeps files and keys on the user's machine; nothing to host | Cloud collaboration from the start | Accepted |
| D-015 | Parked: 3D soundstage, n8n/Zapier importer, monetisation "swarm", ArtCraft bridge, Remotion export, 7-dimension model radar, local model inference | Each is decorative, unbacked, or not part of making a video. Subject to review against the research (D-007) | Building them in the first release | Accepted |
| D-016 | Scheduled runs never publish without a human approval | Unattended publishing is the costliest possible mistake | Fully autonomous publishing | Accepted |
| D-017 | Voiceover length sets scene length; the spec's duration is a target | Narration that is cut off or padded with silence looks broken | Fixed durations from the spec | Accepted |
| D-018 | The vertical version is a reframed render of the same edit, with a per-scene focus point | Cheapest way to deliver both formats; no second edit, no extra generation cost | A separate vertical sequence per project | Accepted |
| D-019 | A schedule belongs to a series: a recipe plus a queue of topics; each run makes a new project | A schedule on one fixed topic would remake the same video | Schedule attached to a single project | Accepted |
| D-020 | Phase order: foundations → headless end-to-end → desktop app → real editing → automation → publishing → ready to sell → breadth | Puts a real video in front of the owner earliest; selling work comes after there is something worth selling | Interface first; selling features first | Accepted |

## Architecture

| ID | Decision | Why | Turned down | Status |
|---|---|---|---|---|
| D-021 | One engine, three front ends (desktop app, command line, agent server) calling one API | No logic duplicated; automation is not an afterthought | Logic inside the interface | Accepted |
| D-022 | Interface in Dioxus, drawn by the Mac's web view | All code is Rust; the web view gives real screen-reader, keyboard and text-scaling support; prototype style sheets carry over | Tauri + React (not all Rust); Slint, egui, iced (weaker accessibility, full restyle) | Accepted |
| D-023 | Integer time base ("flicks"), never floating-point time | Exact for common frame rates and audio sample rates; no drift | Seconds as floats | Accepted |
| D-024 | Edits are commands with inverses; history stores commands, not project copies | Small memory, survives restart, gives agents and people the same edit path | Snapshot-per-edit undo (the prototype keeps 25 full copies) | Accepted |
| D-025 | A project is a folder: SQLite database, the spec file, content-addressed media, caches, renders, logs | Crash-safe, portable, inspectable; media stored once | One large project file; media embedded as text (prototype) | Accepted |
| D-026 | The spec file holds the brief and script; the database holds the production. Two digests: brief and script | Lets research write scenes without invalidating itself, and lets fine edits happen without reopening script approval | Spec as the only store; database as the only store | Accepted |
| D-027 | A scene is a linked group of picture, voice and captions that edit together | Matches how the prototype behaves and what its tests check, while allowing free tracks beside it | Fully independent tracks from the start | Accepted |
| D-028 | FFmpeg and ffprobe run as bundled helper processes | A bad file cannot crash the app; decode memory is returned; simpler licensing | Linking FFmpeg libraries into the app | Accepted |
| D-029 | H.264 through Apple VideoToolbox in an LGPL FFmpeg build; AAC audio | Hardware speed; avoids GPL encoders | x264 (GPL) | Accepted |
| D-030 | One compositor function for preview, scrubbing, thumbnails and export | The only reliable way to keep preview and export identical | Separate preview and export renderers | Accepted |
| D-031 | First compositor runs on the CPU, behind a trait so a GPU one can replace it | Simplest path to correct, deterministic frames; speed measured before optimising | GPU first | Accepted |
| D-032 | Preview delivery is decided by a short throwaway experiment in phase 0 | It is the least certain technical point; cheaper to test than to argue | Committing to one approach on paper | Accepted |
| D-033 | Every AI capability, platform, media backend, compositor, store and secret store sits behind a trait with a real and a stand-in implementation | New models and platforms arrive monthly; tests must not cost money | Calling providers directly from features | Accepted |
| D-034 | Model names, prices, recipes, camera framings, caption styles, looks, presets and prompts are data files | They change faster than releases. The prototype hardcodes model names | Constants in code | Accepted |
| D-035 | Every slow or paid action is a durable job with cost estimate, progress, cancel, retry, resume and a spend cap | A paid product must not lose paid work or surprise the user with a bill | Fire-and-wait calls from the interface | Accepted |
| D-036 | Gemini is the first and only provider at launch of phase 1 | The prototype already uses it and the owner has a key. Subject to review against the model research | Several providers at once | Accepted |
| D-037 | Everything versioned: project database, spec, recipes, API. Older projects migrate forward with a backup; newer ones are refused | Paying users' projects must open after every update | Best-effort loading | Accepted |
| D-038 | Agent edits carry the revision they were based on; stale ones are refused. Spending and publishing by an agent require approval in the app | Stops an agent overwriting a person's work or spending unasked | Trusting agent calls | Accepted |
| D-039 | Baseline machine is an Apple M4 with 16 GB; memory and speed targets are measured in automated tests | Targets that are not measured are not met | Unmeasured goals | Accepted |

## Naming

| ID | Decision | Why | Turned down | Status |
|---|---|---|---|---|
| D-040 | The product name is a placeholder until the owner supplies it. Code uses the neutral prefix `studio-`; the display name, bundle identifier, binary name and project-folder extension come from one brand file | Renaming must be a one-line change, not a search through the code | Building "OpusCraft" into crate names and file formats | Accepted |

## Security, privacy, accessibility

| ID | Decision | Why | Turned down | Status |
|---|---|---|---|---|
| D-050 | Keys and tokens live only in the macOS Keychain; logs are filtered; a test fails if a secret pattern appears in output | A leaked key costs the customer money | Keys in settings files or project folders | Accepted |
| D-051 | File access only inside the project folder or a place the user picked in a system dialog | The prototype has endpoints that read and write paths taken from requests | Free path access | Accepted |
| D-052 | Web research text, model output and imported files are data: never executed, never used as paths, always shown as text | Prevents hostile content steering the app | Trusting model output | Accepted |
| D-053 | No analytics leave the machine by default; crash reports are opt-in and redacted | Privacy is part of the local-first promise | Default-on telemetry | Accepted |
| D-054 | The app targets WCAG 2.2 level AA, including a keyboard-operable timeline, with automated checks on every build and a manual screen-reader pass per release | Accessibility added late is rarely finished | Mouse-first interface with accessibility later | Accepted |
| D-055 | Every export gets captions, a measured caption contrast check and a reading-rate check | The videos themselves should be accessible | Captions as an option | Accepted |

## Selling

| ID | Decision | Why | Turned down | Status |
|---|---|---|---|---|
| D-060 | Customers bring their own AI key in the first release | Selling AI usage needs a server, metering and fraud handling before there is a single buyer | Bundled credits from day one | Accepted |
| D-061 | Sold as a licence through a merchant-of-record service; offline-verifiable signed licence file | They handle payment and tax; paying users are never locked out offline | Own payment system; always-online licence check | Accepted |
| D-062 | Time-limited full trial | The first video should be made before paying | Feature-limited free tier | Accepted |
| D-063 | Direct download, signed and notarised, with signed updates. Not the Mac App Store at first | The bundled helper and free folder access fit poorly with the store sandbox | Mac App Store first | Accepted |
| D-064 | Three checks go to a qualified person before the first sale: codec patent licensing, AI providers' commercial-use terms, name clearance | These are legal questions I cannot settle | Assuming they are fine | Accepted |
| D-065 | Willingness to pay is tested with five outside creators at the end of phase 2, before any selling work is built | It is now the largest risk and the cheapest to test early | Building licensing first | Accepted |

## Process

| ID | Decision | Why | Turned down | Status |
|---|---|---|---|---|
| D-070 | Every change passes formatting, strict lints, all tests, licence and vulnerability checks, and interface accessibility checks | Quality gates that are optional get skipped | Manual checking | Accepted |
| D-071 | Tests: unit, property tests for edits, reference frames for rendering, pipeline tests with stand-in providers, one end-to-end test that inspects a real MP4 | Each catches a class of failure the others miss | Unit tests only | Accepted |
| D-072 | Each phase gets its own detailed plan when it starts, and ends with a written check against its exit criteria | Planning seven phases in detail now would be fiction by phase 3 | One master plan for everything | Accepted |
| D-073 | Market research is recorded in `docs/research/` with numbered sources, honest source counts, and a list of what could not be verified | The owner asked for research-backed scope; claims must be traceable | Summaries without sources | Accepted |

---

## Competitive scope (added 2026-11-12)

Basis: [00-feature-map.md](../research/00-feature-map.md). Research was stopped early by the owner (D-009); about 26 pages were read in full. Decisions below that rest on general knowledge and not on that research are marked †.

| ID | Decision | Why | Turned down | Status |
|---|---|---|---|---|
| D-009 | **Owner:** research stops here; plan from what was gathered | Usage limits; owner's instruction | Further research rounds | Owner |
| D-041 | Seven style rules reshape every borrowed feature: written brief; money quoted and approved; nothing invented on screen; your files stay yours; keyboard and agent parity; recipes not just templates; clean hand-off | "In our style" needs a definition that can be checked | Copying competitors' features as they are | Accepted |
| D-042 | Features are sorted into Tier 1 (before selling), Tier 2 (distinctive, our way), Tier 3 (after first sale) and Hand-off | "Include everything" cannot be built at once by any team; order is the real decision | One undifferentiated feature list | Accepted |
| D-043 | A second way in: long video to shorts, with reasons shown for each proposed clip † | It is what OpusClip-class buyers pay for and reuses the same engine | Topic-to-video only | Accepted |
| D-044 | No "virality score" or any invented rating; proposed clips and checks show their reasons † | Conflicts with D-013; such scores cannot be backed | Matching competitors' scores | Accepted |
| D-045 | Recipe library and brand kit are in the first sellable release † | Table stakes for anyone coming from Canva | Recipes as three example files | Accepted |
| D-046 | Edit by transcript, filler and silence removal, and animated captions move up to phases 3–4 † | Expected by CapCut and Descript users | Leaving them to "later" | Accepted |
| D-047 | Motion graphics are data-driven templates drawn by the studio's own compositor † | Keeps one renderer (D-030) and no JavaScript in the product (D-002) | Embedding Remotion or a browser renderer | Accepted |
| D-048 | Professional-editor parity is reached by hand-off (OTIO, FCPXML, EDL; later Resolve's agent server), not by rebuilding | Resolve 21.1 ships an agent server (researched); rebuilding Premiere is not feasible | Multicam, colour management, plug-ins in-house | Accepted |
| D-049 | A second AI route through one aggregator arrives in phase 3; which one is chosen then | Researched: Veo and Imagen withdrawn from the Gemini API and another vendor's video API shut down within four months. Replaces the timing in D-036; Gemini remains first | Staying single-provider until after launch | Accepted |
| D-056 | Captions are timed by transcribing the finished voice track; long audio is transcribed in pieces | Researched: Gemini speech returns no word timings; word-timed transcription is capped at 30 minutes per file | Estimating word timings from text length (the prototype's method) | Accepted |
| D-057 | The video-generation interface models task, duration, resolution, aspect, reference images, first and last frame, and polling; scenes longer than a provider's clip limit are several clips | Researched: Gemini video is 15 s per clip with these controls and no seed | A simple prompt-in, video-out interface | Accepted |
| D-058 | `lyria-3.5` replaces `lyria-3-pro-preview`; all other prototype model names are kept | Researched against official model and deprecation lists | Keeping a previous-generation model | Accepted |
| D-059 | Stock media comes through free stock services with the user's own key, with the licence recorded per asset † | Table stakes; avoids shipping or licensing a library ourselves | Bundling a stock library | Accepted |
| D-066 | Pre-publish checks are a named feature: length limits, safe zones, captions, AI disclosure, originality prompts | Researched (search summaries): tightening platform rules on inauthentic and undisclosed AI content | Leaving compliance to the user | Accepted |
| D-067 | Recipes require an original thesis and sources | The "recreate winning concepts" pattern is what platform rules target | Clone-a-video recipes | Accepted |
| D-068 | From the linked YouTube video, take: spend gate and cost log, second fact-check pass, recipe-choosing director, guided intake, thumbnail in the same job, deliverable pack. Do not take: lead scraping, cold outreach, partner pitching, e-book generation, coaching bots | Researched (full transcript). The rejected parts are sales automation with legal and platform risk, not video making | Building the whole bundle | Accepted |
| D-069 | The agent skills pack returns to scope (phase 5); the 3D stage returns as later "scene staging" | Skills are how coding agents use tools like this; ArtCraft shows staging is a real control technique (researched). Amends D-015 | Leaving both parked | Accepted |
| D-074 | Voice cloning only with recorded consent from the voice's owner; avatars and dubbing after first sale † | Legal and trust risk outweighs early value for faceless video | Shipping cloning in the first release | Accepted |
| D-075 | Reframing uses on-device face and subject detection on the Mac † | No per-use cost and footage never leaves the machine. To be verified when phase 4 is planned | Cloud tracking services | Accepted |
| D-076 | ArtCraft-family code (permissive licences) may be studied; it is not taken as a dependency now | Researched: the apps are pre-1.0, history was reset, maturity unproven | Building on FilmCraft or its shared libraries | Accepted |
| D-077 | Stay on Dioxus's web-view renderer; note its newer no-web-view renderer as a later option | Researched: it exists at 0.7 with optional screen-reader support, but is newer. Amends D-022 with a future path | Switching to it now | Accepted |
| D-078 | New crates `studio-library` (all data: recipes, brand kits, styles, templates, presets) and `studio-analyze` (transcripts, cuts, shot and clip detection, reframing) | The competitive features need a home that keeps data out of code and analysis out of the editor | Spreading them across existing crates | Accepted |
| D-079 | Phases renumbered: 3 a real editor; 4 edit by words and long-to-short; 5 automation; 6 publishing; 7 ready to sell; 8 after first sale. Phases 0–2 unchanged. Replaces the order in D-020 | Competitive Tier 1 must land before selling, but nothing moves ahead of the first real video | Inserting competitive features before the core path works | Accepted |

## Phase 0 build decisions (added 2026-11-12)

Plan: [2026-11-12-phase-0-foundations.md](../superpowers/plans/2026-11-12-phase-0-foundations.md). Exit check: [phase-0-exit.md](../phases/phase-0-exit.md).

| ID | Decision | Why | Turned down | Status |
|---|---|---|---|---|
| D-080 | Local git repository; the export committed untouched on `main`, then moved into `prototype/` on branch `phase-0-foundations`. Nothing pushed | Keeps the prototype intact and recoverable while freeing the root for the workspace | Building beside the prototype's files | Accepted |
| D-081 | Rust edition 2024, toolchain pinned to 1.98.1 | Already installed; reproducible builds | Floating toolchain | Accepted |
| D-082 | A scene has `duration` (what plays) and `target_duration` (what the spec asks for) | D-017: voice length sets the first, the spec holds the second | One duration | Accepted |
| D-083 | Trims, rolls and markers do not touch the script; split, move, delete, narration, camera and style do | Fine edits must not reopen script approval | Every edit reopening approval | Accepted |
| D-084 | Scene length limit is 600 s, replacing the prototype's 30 s cap on trims | Long-form scenes | Keeping 30 s | Accepted |
| D-085 | Approval counts only when pinned to the exact script that was approved | The prototype accepted an approval with no pin | Unpinned approval | Accepted |
| D-086 | Brief digest: title, topic, thesis, recipe. Script digest: scenes, render settings, body. Schedule and platforms in neither | Changing when or where a video publishes must not invalidate what was approved | One digest over everything | Accepted |
| D-087 | On a script edit the spec file is written before the database commit. Opening never applies a changed spec by itself | A crash can keep the in-flight edit but never lose earlier work; opening must not modify | Applying on open | Accepted |
| D-088 | YAML is read and written with `serde-saphyr`. **Replaces the plan's `serde_yaml_ng`**, which the dependency check rejected: it relies on `unsafe-libyaml`, archived and unmaintained | The spec file is hand-edited and may be shared; a maintained parser in safe Rust is the right call | `serde_yaml` (deprecated), `serde_yaml_ng` (rejected by the check) | Accepted |
| D-089 | Known limitation: front-matter comments are lost when the app rewrites the spec file; the body is kept exactly | Acceptable for now | Comment-preserving writer | Accepted |
| D-090 | Preview frames travel from the engine to the interface over a custom protocol as raw pixels painted on a canvas | Measured: 60 frames per second at 960×540, no frame slower than 24 per second, 5 ms transport. Settles D-032 | A native graphics surface (not built; kept as fallback) | Accepted |
| D-091 | FFmpeg as a helper process is confirmed: 8× real time for 1080p hardware encoding, 25 ms to start a probe, raw-frame piping at 8× real time. The installed Homebrew build is GPL and cannot ship; the product needs its own build | Measured. Confirms D-028 and D-029 | Shipping the Homebrew build | Accepted; shippable build made, see D-098 |
| D-092 | Keychain access uses `keyring-core` with the Apple store only, not the all-platform `keyring` bundle | The bundle pulls Linux crates the dependency check rejects as unmaintained; its own documentation tells applications to do this | The all-in-one bundle | Accepted |
| D-093 | A fifteenth command, `RestoreMarker`, puts a removed marker back exactly | Adding a marker pulls its time inside the sequence, so it cannot undo the removal of one that scene edits left past the end. Found by a property test | Reusing `AddMarker` | Accepted |
| D-094 | A roll edit never pushes either scene past the 600 s limit | The plan only guarded the minimum; a property test produced a 600.001 s scene | — | Accepted |
| D-095 | The last spec the app wrote is also stored in the database, and the spec file is compared in full, not just by digest | The file can be hand-edited into something invalid and the project must still open; a hand edit to the schedule must not be overwritten | Reading the spec only from the file | Accepted |
| D-096 | The reading-rate rule flags all four scenes of the prototype's own sample (they need 6.5–7.1 s and last 6.0–6.5 s). Kept as a warning, never blocking; not raised for scenes with no narration | It is a true finding about the sample, and the rule is advisory | Loosening the rule to make the sample pass | Accepted |
| D-097 | No subagents and no independent reviewer for the build (owner's instruction); the final review is the author's own | Owner's choice, to limit usage | Fresh reviewer per task or at the end | Owner |
| D-098 | The product's FFmpeg is built from source by a fixed recipe: version 8.0.1, no GPL or "nonfree" parts, Apple's encoders, system zlib, only the formats a first release needs. The recipe fails unless every required part is present and nothing outside macOS is linked | Built and measured: LGPL 2.1 or later, 6.2 MB + 6.0 MB, 8.4× real time for 1080p, same speed as the GPL build. The first attempt silently lost PNG, hence the by-name check. Completes D-091 | A prebuilt third-party binary (licence and contents not under our control) | Accepted |
| D-099 | The FFmpeg source archive is pinned by SHA-256, cross-checked with the checksum Homebrew records. Its release signature is not yet verified | `gpg` is not installed on the baseline machine; two independent sources agreeing is adequate for an experiment, not for a release | Signature check now (needs a new tool installed) | Accepted; signature check owed in phase 7 |
| D-100 | The FFmpeg build targets Apple silicon and macOS 13.0 or later. Both are placeholders | The design names no minimum system; without a setting the build ran only on macOS 26. Intel support is a second build and its own measurement | Building universal now | Accepted; owner to confirm before release |
| D-101 | Phase 1 tests run against the shippable FFmpeg build, not the installed one | The installed build has encoders (x264, x265) the product cannot ship; a test that passes only with them would hide a release failure | Testing with whatever is on the path | Accepted |
| D-102 | The picture and sound path is synchronous; only providers, jobs and the pipeline are async (tokio) | Rendering is CPU work and pipes; an async runtime there adds nothing and hides back-pressure | Async everywhere | Proposed in the phase 1 plan |
| D-103 | `studio-pipeline` starts in phase 1 with only the ungated production steps (estimate, generate, render); gates and schedule still arrive in phase 5 | "One command" needs an orchestrator the desktop app can reuse | Orchestrating inside the command-line tool | Proposed in the phase 1 plan |
| D-104 | Six new edit commands: set a scene's picture, set its voice, add or remove a track, add or remove a clip. None reopens script approval | Generated media must enter the project through undoable commands like every other change | Writing media references directly | Proposed in the phase 1 plan |
| D-105 | Word timings belong to the voice asset, not to project state; the renderer falls back to the phase 0 estimate | A transcript is a fact about a sound file and must not bloat undo history | Storing cues on the scene | Proposed in the phase 1 plan |
| D-106 | Stills are decoded by the FFmpeg helper, not inside the app | Generated and imported files are untrusted (design 8.2) | An in-process image library | Proposed in the phase 1 plan |
| D-107 | Text is drawn with bundled open-licence fonts (Inter, Noto Sans Devanagari). A caption character no bundled font covers raises a warning | Same pixels on every machine; a sold product cannot ship Apple's fonts | System fonts | Proposed in the phase 1 plan |
| D-108 | Music is ducked according to where voice clips sit on the timeline, not by analysing the sound | Deterministic and works on a stream | Signal-driven ducking | Proposed in the phase 1 plan |
| D-109 | Loudness: measure the whole mix, apply one gain, limited so the true peak stays at or below −1 dBTP; no limiter; the report shows the measurement | A very dynamic mix may land below target; the design says to show what was measured | A limiter in phase 1 | Proposed in the phase 1 plan |
| D-110 | The video-generation interface is not defined yet; phase 1 video is stills with camera moves | An interface with no implementation and no caller is a guess | Defining it now | Proposed in the phase 1 plan |
| D-111 | The vertical version crops around the centre of each picture; a per-scene focus point waits for a screen that can set it | Nothing in phase 1 can set it | Adding the field now | Proposed in the phase 1 plan |
| D-112 | A job is one provider call or one export. A finished job with the same key (capability, model, prompt version, request) is reused at no cost; this is also how an interrupted run resumes | Makes the one command safely repeatable. Known gap: a call completed in the instant before a crash could be paid for twice | Resuming in-flight calls | Proposed in the phase 1 plan |
| D-113 | A daily spend ledger lives outside projects, in the user's application-support folder | The day cap must hold across projects | Per-project caps only | Proposed in the phase 1 plan |
| D-114 | Cost estimates use the higher prices already announced for after the introductory period | An estimate may be too high, never too low | Today's lower prices | Proposed in the phase 1 plan |
| D-115 | Transcribing audio longer than 30 minutes is refused with a plain reason; cutting and stitching waits for phase 4 | Phase 1 transcribes one scene's voice at a time | Stitching now | Proposed in the phase 1 plan |
| D-116 | The FFmpeg recipe moves from `spikes/ffmpeg/` to `tools/ffmpeg/`; the engine refuses a helper built with GPL or "nonfree" parts | It is no longer an experiment; enforces D-101 | Leaving it under spikes | Proposed in the phase 1 plan |
| D-117 | The unmaintained-crate advisory for `ttf-parser` (RUSTSEC-2026-0192) is accepted, by name, in `deny.toml` | It is reached only through the text library's font database and parses only the two bundled fonts; it is unmaintained, not vulnerable. Replacing the text stack would cost far more than the risk | Replacing cosmic-text now | Accepted; revisit before user-supplied fonts (phase 3) |
| D-118 | The Gemini client sends `"store": false` on every call, and `Api-Revision: 2026-05-20` where Google's pages show it (picture, music, text, research) | The API stores requests by default; the studio never chains calls, and a sold product should not leave customers' scripts in a third party's stored-interaction list | Default storage | Accepted; verify in the live smoke test |
| D-119 | Pictures are requested as JPEG, the only format the picture call's documentation lists | Nothing in the pipeline may assume PNG from a provider | Assuming PNG | Accepted |
| D-120 | A daily-quota 429 (`quota_exceeded`) is a refusal, not a retry; a per-minute 429 is retried | Waiting seconds cannot help until midnight Pacific | Retrying both | Accepted |

## Owner clarification: open-source and no current paid model (2026-11-12)

| ID | Decision | Notes | Status |
|---|---|---|---|
| D-121 | The project may be open source and has no current paid/subscription or required-spend model | Supersedes the commercial-only implementation assumptions in D-003 and D-060–D-065 for current scope. It does not select a software licence, authorize public release, promise zero operating cost, or prohibit revisiting optional funding/services later. See [the decision audit](../research/codex-independent-review-2026-11-12/13-open-source-cost-and-ffmpeg-decision-audit.md). | Owner |
