# Where we stand: our tool against all 39, the gaps, the languages, the phases

Date: 2026-11-12. Licence: Apache-2.0. Not legal advice.
Builds on the teardown review (`2026-11-12-teardown-review-and-decisions.md`) and the measurements (`docs/phases/measurements-2026-11-12.md`).

Labels: **[measured]** on this Mac (Apple M4, 10 cores, 16 GB) today. **[verified]** checked at the source. **[judgement]** my assessment from the teardown and the repos' own descriptions. **[unverified]** not checked.

## 1. Where we stand, in one page

**What we are:** a 20,000-line Rust engine (13.6k source, 6.7k test) that turns a script file into a checked, captioned, loudness-matched video, with the cost shown first and a hard cap. One 16 MB program plus a 12 MB media helper.

**Coverage against 13 of the tools** over 26 capabilities (2 = has it, 1 = partly, 0 = no; **[judgement]**, matrix in section 3):

| Tool | Coverage |
|---|---|
| OpenMontage | 79% |
| **Ours** | **54%** |
| FilmCraft | 54% |
| OpenShorts | 42% |
| ffmpeg-skill | 40% |
| MoneyPrinterTurbo, AutoClip | 37% |
| Lemo-Opuscar, NarratoAI | 35% |
| ArtCraft | 27% |
| short-video-maker | 25% |
| SoundCraft, LosslessCut | 19% |
| Remotion | 17% |

Read this carefully: we tie FilmCraft, but on **different** capabilities, so the two are complements, not rivals. OpenMontage leads on breadth by a wide margin; it also needs Python, Node and FFmpeg installed, has no packaged release, and keeps its rules in prompts.

**Where we lead or tie the best tool (11 of 26):** cited research, script from a model, image generation, narration, word timings, styled captions, cost estimate and caps, resume and per-scene redo, approval gates, deterministic output with tests, single binary.

**Where every other tool beats us (15 of 26):** video-clip generation, own-footage editing, timeline editor, effects, audio mixing depth, platform presets and checks, long-to-short, agent surface (MCP, skills), self-checks, plugins and styles, interchange, publishing, local models, Indic depth, accessible interface.

**The four measured facts that decide where to work:**

1. **Rendering is already near the hardware limit.** Ours: 192 frames/s, 500 MB. The Mac's H.264 hardware encoder tops out at about **229 fps** at 1080p **[measured]**. Faster compositing can gain at most about 20% on a full render at 1080p.
2. **The slow part of a full build is the provider, not us.** A 12-scene build took 3 min 37 s. Two transcription calls were rate-limited ("slow down", waits of 44 s and 59 s, three attempts, 106 s) and kept the run open to the end **[measured]**. Jobs used 2.76 of the 4 allowed slots on average (peak 4); the music job waited 79 s before starting.
3. **Money is pictures.** 77.5% of cost; voice and timings together 12.3%.
4. **An edit costs about 33 s and 5 cents,** of which 25 s is the picture provider and 9.8 s is a full re-render that a segment cache would cut to about 2 s.

## 2. Our tool against each of their 39

"They beat us" and "we beat them" are **[judgement]** from the teardown; numbers marked measured are from today. The last column says what to do.

### Engines and editors

| # | Tool | They beat us at | We beat them at | Action |
|---|---|---|---|---|
| 01 | **FilmCraft** (Rust NLE, 327k lines, alpha) | Timeline editing, 304 effects, 45 export presets, OTIO/EDL/FCPXML/AAF, 17-tool MCP, local Whisper/Kokoro | Script-to-video automation, cost and approvals, AI job reuse, memory (500 MB vs 1.2 to 2.0 GB **[measured]**), size (28 MB vs 186 MB **[measured]**) | Interoperate through OTIO; study its GPU path for 4K; optional pure-Rust encoder |
| 02 | **ArtCraft** (GUI for generative media) | 42 video and 24 image models, desktop canvas, draft-estimate-send flow | Headless use, hard caps, scriptability, no scraping of consumer sites | Take capability snapshots and the mismatch policy; never its scrapers |
| 03 | **SoundCraft** (DAW) | Audio chain (HPF, de-esser, compressor, limiter), MCP file roots | End-to-end flow | Take file roots for our MCP; the voice chain when a real mix needs it |
| 10 | **Remotion** (React video) | Motion-graphics ecosystem, large community | No Chromium (their demo peaked 2.5 GB, **[teardown]**); no company-size licence limit | Integrate only, as an optional user-installed tool |
| 11 | **Revideo** | Render-as-a-service API shape | Memory, no browser, no default telemetry (theirs posts to PostHog) | Idea only; nothing to take |
| 12 | **Motion Canvas** | Penner easing set, spring tween | n/a | Take the easing and spring presets for camera and callout motion |
| 13 | **Manim CE** | Math animation; hash-keyed partial-render cache | Install (theirs fails without cairo/pango) | Take the cache idea (segment cache) |
| 20 | **Manim (3b1b)** | GPU renderer in wgpu and WGSL | n/a | Reference if we ever need GPU compositing |
| 04 | **Lemo-Opuscar** (99 film styles) | Art direction library, reading-time and speech round-trip checks | Memory (500 MB vs 6.0 GB, theirs measured by the teardown), no Chrome, reproducible frames | Write our own style packs (their prose is non-commercial); take the checks |

### Pipelines and apps

| # | Tool | They beat us at | We beat them at | Action |
|---|---|---|---|---|
| 09 | **OpenMontage** (AGPL, 10 pipelines, 60 providers) | Breadth (79% vs 54%), real-footage path, clip factory, local zero-key voices, scored provider choice | One binary, deterministic engine, per-scene reuse, verified costs, edit loop at 33 s | Idea only, no code: provider scoring, tool manifests |
| 08 | **MoneyPrinterTurbo** (143k stars) | Stock-footage sourcing, many voice and model providers, web UI, community | Quality gates, caps, speed (their moviepy compositing is the stated hotspot), determinism | Take caption alignment (done), codec fallback, font check |
| 06 | **charles-video-maker** | Fact-check gate on every claim with a source status | Cited research is built in | Extend our number check to claim-to-source checks |
| 05 | **claude-video** | Talking-head layer, dubbing | Tests, cost control | Later: a presenter layer |
| 07 | **mv-director** | Beat and bar detection, per-character lyric timing | n/a | Skip; music-video niche |
| 19 | **NarratoAI** | Commentary-over-footage model, CapCut/JianYing draft export | Cleaner legal posture (no drama re-cutting) | Evaluate the narration/original flag and a CapCut export later |
| 18 | **ShortGPT** | Nothing current (last push Feb 2025) | Everything | Take the Indian-language code mapping as data |
| 24 | **short-video-maker** | REST and MCP in one small server | Quality, no Chromium | Same shape for our MCP |
| 23 | **claude-code-video-toolkit** | Pre-render QC list, pacing, many model integrations | Single binary | Take the QC checklist (missing media, narration longer than scene, dead air over 3 s) |
| 28 | **faceless-youtube-video-creation** | Nothing | Everything | Note one trap: concat lists need the last image repeated |

### Clippers and cutters

| # | Tool | They beat us at | We beat them at | Action |
|---|---|---|---|---|
| 16 | **OpenShorts** (MIT core) | Long-to-short, reframing layouts, publishing, CLI and MCP | Cost control, determinism | Phase D, from the schema and layouts ideas |
| 26 | **AutoClip** | One-Euro crop smoothing for 9:16, local LLM through Ollama, resume runner | Cost caps | Take smoothing and an Ollama text provider |
| 17 | **ClipMint** | Hinglish romaniser, content-aware clip ranking | Tests | Later: a Hinglish caption mode for Indian creators |
| 25 | **AI-Youtube-Shorts-Generator** | Nothing (tiny, low quality re-encode) | Everything | Take temporal suppression of overlapping highlights |
| 15 | **SupoClip** (AGPL) | Performance feedback into ranking | n/a | Idea only, later |
| 39 | **LosslessCut** (GPL) | Keyframe-aware cutting, many edit-list formats | n/a | Idea only: design of smart cut and the format list |
| 14 | **ffmpeg-skill** (42 scripts) | Platform presets with safe areas, Indic-aware wrapping, smart cut, MCP generated from the CLI | Memory and install (theirs needs Python and FFmpeg) | Top reuse source: presets as data, contract, MCP from our command list |
| 27 | **claudeclip** | Nothing (1.6k lines, 0 stars) | Everything | None |

### Skills, automation, models

| # | Tool | They beat us at | We beat them at | Action |
|---|---|---|---|---|
| 22 | **Remotion Agent Skills** | Skill router packaging | n/a | Write our own `SKILL.md` and `AGENTS.md` (no licence file, so idea only) |
| 21 | **manim-skill** | Timing lint by simulation | n/a | Idea: a pre-render timing lint |
| 32 | **n8n** | Workflow automation, thousands of integrations | Not a competitor | Integrate only: a webhook later |
| 29 | **ComfyUI** (GPL) | Local image and video generation, node GUI | Not a competitor | HTTP provider to a separate process; never link |
| 30 | **Wan 2.2** | Open video model | Not a competitor | Through ComfyUI; weights licence unverified |
| 31 | **ComfyUI-WanVideoWrapper** | Step-cache speedups for diffusion | Not a competitor | None |
| 33 | **edge-tts** (LGPL, unofficial) | Free voices in 21 Indian locales | Official, supported providers | Skip as a default |
| 34 | **faster-whisper** | Local speech recognition | n/a | Sidecar, off by default |
| 35 | **auto-subtitle** | Nothing (unmaintained since 2023) | Everything | None |
| 36 | **Indic Parler-TTS** | Local Indic voices, 21 languages | Gemini quality and zero setup (**[unverified]** which sounds better) | Sidecar plugin |
| 37 | **IndicF5** | Voice cloning, 11 languages | n/a | Later; code has no licence file, so idea only |
| 38 | **IndicConformer** | Indic speech recognition, 22 languages | Gemini timings work today | Sidecar for real footage |

## 3. Capability matrix behind the scores

2 = has it, 1 = partly. **[judgement].** Order of columns: Ours, FilmCraft, ArtCraft, SoundCraft, OpenMontage, MoneyPrinterTurbo, Remotion, Lemo, ffmpeg-skill, OpenShorts, AutoClip, NarratoAI, short-video-maker, LosslessCut.

| Capability | Ours | FC | AC | SC | OM | MPT | Rem | Lemo | ffs | OS | Auto | Nar | svm | LC |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Cited research | 2 | | | | 2 | | | | | | | | | |
| Script from a model | 2 | | | | 2 | 2 | | 1 | | 1 | 1 | 2 | 1 | |
| Image generation | 2 | | 2 | | 2 | | | | | | | | | |
| Video-clip generation | | | 2 | | 2 | 1 | | | | | | | 1 | |
| Narration | 2 | 1 | 1 | | 2 | 2 | | 2 | | 1 | | 2 | 2 | |
| Word timings | 2 | 1 | | | 2 | 2 | 1 | 2 | 2 | 2 | 1 | 2 | 2 | |
| Styled captions | 2 | 2 | | | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 2 | |
| Indic shaping and languages | 1 | 1 | | | 1 | 1 | | | 2 | 1 | 1 | | | |
| Own footage | | 2 | | | 2 | 1 | | | 2 | 2 | 2 | 2 | | 2 |
| Timeline GUI | | 2 | 2 | 2 | 1 | 1 | 1 | | | 1 | 1 | 1 | | 2 |
| Effects, motion | 1 | 2 | | | 2 | | 2 | 2 | 1 | 1 | | | 1 | |
| Audio mix | 1 | 2 | | 2 | 2 | 1 | | 2 | 2 | 1 | | 1 | | |
| Presets and checks | 1 | 2 | | | 2 | 1 | | 1 | 2 | 1 | 1 | 1 | 1 | 1 |
| Long-to-short | | 1 | | | 2 | | | | 1 | 2 | 2 | | | |
| Agent surface | 1 | 2 | | 2 | 2 | 1 | 1 | 1 | 2 | 2 | 1 | | 2 | |
| Cost and caps | 2 | | 2 | | 2 | 1 | | | | | | | | |
| Resume and reuse | 2 | 1 | 2 | | 1 | 1 | | | | 1 | 2 | 1 | | |
| Approval gates | 2 | | | | 2 | | | | | | 1 | 1 | | |
| Self-checks | 1 | 1 | | | 2 | 1 | | 2 | 2 | 1 | 1 | | | |
| Plugins and styles | | | | | 2 | | 1 | 2 | 1 | | | | | |
| Interchange | | 2 | | | | | | | | | | 2 | | 2 |
| Publishing | | | | | 1 | | | | | 2 | | | | |
| Local models | | 2 | | | 2 | 1 | | 1 | | 1 | 2 | 1 | 1 | |
| Determinism and tests | 2 | 2 | 1 | 2 | 1 | | 1 | | 2 | | 1 | | | |
| Accessible interface | | | 1 | | | | | | | | | | | 1 |
| Single binary | 2 | 2 | 1 | 2 | | | | | | | | | | 2 |

## 4. From every perspective

**Platform.** Today: macOS on Apple silicon only; the media helper and the encoder are Mac-specific (VideoToolbox, AudioToolbox). The H.264 hardware encoder tops out at about 229 fps at 1080p on this Mac **[measured]**; a base M4 has one video encoder engine, so running two encodes at once is not expected to help (**[unverified]**). Windows and Linux need an encoder: per-platform FFmpeg builds (NVENC, AMF, VAAPI), or FilmCraft's pure-Rust H.264 (60 to 97 fps here **[measured]**), or `openh264` (BSD-2-Clause **[verified]**). Plan: Mac first, Linux headless second (servers, CI, agents), Windows third.

**Memory.** 500 MB for a 73 s 1080p render, 887 MB for ten minutes earlier **[measured]**. A 1080p RGBA frame is 8.3 MB; 4K is 33.2 MB. Rule: in-flight frames get `min(512 MiB, RAM/16)`. This is already better than every compared tool; do not spend effort here beyond buffer reuse (the render shows 761,000 page reclaims, i.e. heavy allocation churn, **[measured]**).

**Speed** (section 5 has the numbers and the order).

**UI, design, ease of use.** There is no UI yet; the plan stands (Dioxus on the system web view). What the comparison adds: the best-liked tools win on three things we should copy as *behaviour*, not as code: a **gallery of finished outputs** (Lemo-Opuscar, OpenMontage), **one-line start** (a `SKILL.md` and an MCP config), and a **board that shows what the run is doing and what it costs** (OpenMontage's Backlot, ArtCraft's draft sheet). Ours should have a first-run with no key (the free stand-in already exists), a review screen with the script's words beside the heard words (now possible), and cost shown before every paid step (done in the engine).

**Accessibility.** No tool in the set makes real accessibility claims (FilmCraft's README makes none; two score 1 of 2 on interface). Our choice of the web view for screen-reader support is a real differentiator **if we test it with VoiceOver**; until then it is a claim. Plan it as a gate for the app phase, not a feature.

**Features to add** (ranked by how many compared tools have them and how much it moves our coverage): footage import and cut; platform presets with safe areas; MCP and `SKILL.md`; interchange; long-to-short; self-check depth; plugin/style packs; local voices and recognition; video-clip generation through providers.

**Options to add** (settings the comparison shows users expect): remember per-project options (image size, voice, language were not remembered; a retry without the flag changed the work, **[measured]**); a mismatch policy (upgrade, downgrade, refuse); pace and concurrency limits per provider; a "draft quality first" mode (1K pictures, $0.0336 vs $0.0504); picture reuse across scenes (halves cost, section 6 of the earlier document); camera-move changes that do not remake the picture; per-platform output presets; caption style presets (the spring animation); fail-closed or warn-only for the voice check.

**Market standard.** Shorts, Reels, TikTok and the Indian platforms (Moj, ShareChat) all want 9:16 with safe areas for their interface overlays and −14 LUFS; our presets are 1080×1920 and 1920×1080 with a −14 LUFS check but no per-platform safe areas **[judgement]**. The values in ffmpeg-skill's table are the author's own and are **[unverified]** against platform pages.

**Security and privacy.** Strong: keys in the Keychain, secrets redacted from logs, model output treated as data, no telemetry (Revideo posts to PostHog by default), files recognised by contents, a helper process with time limits. Gaps to close before public release: the MCP file-root boundary, signed and notarised builds, a software bill of materials, a security policy file. Never ship what the teardown flags: consumer-session scrapers, anti-bot code, OAuth reuse of consumer sign-ins, watermark removal.

**Legal.** Apache-2.0 now in place. Open items: patent position for H.264/AAC (ask a lawyer before distributing outside the Mac), model licences for any local weights, platform rules on synthetic media labels (the report's claims are **[unverified]**), and the YouTube "inauthentic content" wording, which I checked **[verified]**.

**Future scope.** Agents will drive more of this: a stable command registry is worth more than any single feature. Providers churn fast (four models in the Vertex script run were already retired); the engine's survival depends on capability snapshots and a second provider. Local models will become good enough for Indic voice and recognition; the sidecar protocol lets us absorb them without a rewrite.

## 5. What to speed up, with the numbers

**Measured breakdown of a 73 s 1080p render** (10.25 s wall, 50 s CPU, 8 s kernel, 5.7 of 10 cores busy):

| Where the time goes | Evidence | Verdict |
|---|---|---|
| Sampling the moving picture (tiny-skia, high-precision pipeline) | about two thirds of compute samples | Worth reducing, but the wall is bounded by the encoder |
| Layer composition and text | about 20% of compute samples | Fine |
| Moving frames to the encoder through a pipe (8.3 MB each) and reading results | 14.6 GB through a pipe; 8 s of kernel time | Send half the bytes (planar YUV420 or NV12) |
| Hardware encoder | ceiling about 229 fps | Cannot be beaten at 1080p H.264 on this Mac |

**Ranked levers**

| # | Lever | Expected effect | Basis |
|---|---|---|---|
| S1 | **Smarter provider scheduling:** start music at time zero; keep the provider busy up to a learned limit (back off on "slow down", raise when clear); pace calls to each model's rate limit; cancel and retry a call that exceeds its normal time | Full build from 3 min 37 s to about 60 to 110 s. Simulation: useful job time (12 pictures at the 25 s median, 12 voices, 12 timings, one track) is 401 s; ÷ 4 slots ≈ 100 s, plus a 9 s render. Measured: 207 s of generation, 572 s of summed job time, because two rate-limited calls waited 44 to 59 s each and slots sat idle | **[measured]** inputs, **[estimate]** result; test E5 (about $0.78) |
| S2 | **Segment render cache** keyed by scene content and encoder settings | Edit re-render 9.8 s to about 2.3 s; edit 33 s to about 26 s (−23%) | **[estimate]**; test: frames identical to a full render |
| S3 | **Send YUV420 or NV12** instead of RGBA to the encoder | Cuts 8.3 MB to 3.1 MB per frame; kernel time down; wall time barely changes (encoder-bound) | **[estimate]** |
| S4 | **Reuse buffers** (761k page reclaims) | Lower sys time and peak memory | **[measured]** symptom |
| S5 | **Pre-scale each picture once** per scene to the size the camera move needs | Less sampling work per frame | **[estimate]** |
| S6 | **Draft mode:** 1K pictures first | Picture cost −33% ($0.0336 vs $0.0504); latency not measured | prices **[verified]** |
| S7 | **GPU compositing (wgpu, WGSL)** | Only matters at 4K or with heavy effects; not at 1080p H.264 | **[measured]** ceiling |
| S8 | **Local forced alignment** to replace the transcribe calls (saves $0.06 per 12 scenes, 7.7%, and the rate-limit stalls) | Quality for Indic unverified | later |

The picture call is the floor of an edit (median 25 s, slowest 36 s, **[measured]** over 33 calls); nothing on our side removes it. Music is slower (median 37 s). Speech (3.4 s) and transcription (1.9 s median) are fast when not rate-limited.

## 6. Which language where

Rust is as fast as C and C++ for this work; a language change never makes the same algorithm faster by itself. Speed comes from the algorithm, from hardware offload, and from hand-tuned codec code. So the question is where an *ecosystem* is better, not where the language is faster.

| Layer | Language | Why |
|---|---|---|
| Spec, commands, store, jobs, spend gate, providers (HTTP), CLI, MCP server, audio analysis, orchestration | **Rust** | The reason the engine is testable and small: a 20k-line engine passing 268 tests with `unsafe` forbidden |
| CPU compositor and text | **Rust** (tiny-skia, cosmic-text) | Verified Devanagari shaping; reproducible frames |
| H.264/AAC encoding on the Mac | **Apple's hardware via the FFmpeg helper (C and assembly)** | Ceiling 229 fps; pure Rust software H.264 is 60 to 97 fps here |
| Decoding, demuxing, other codecs | **FFmpeg (C and assembly)** | Decades of hand-tuned code; we keep it as a separate process with limits |
| GPU compositing, scaling, colour conversion (only if needed) | **WGSL through wgpu (Rust host)**, or Metal Shading Language | The one place a different *language* helps, because it runs on the GPU. Not needed at 1080p |
| Zero-copy encode, face and saliency detection, Apple Speech, Core ML on the Neural Engine | **Swift in a small helper process** | Only Apple's frameworks reach these well. Do it only if a measured need appears; the pipe cost today (8 s of kernel time) does not move the wall clock |
| Local speech recognition and language models | **C++ runtimes (whisper.cpp, llama.cpp, CTranslate2, ONNX Runtime) as separate processes**, or Rust's `candle`/`ort` | The ecosystem is C++; wrapping crates may lag or be archived (`whisper-rs` is) |
| Indic voice and recognition models (Parler-TTS, IndicF5, NeMo) | **Python in a sidecar** | The models ship in Python; a sidecar keeps it out of the core |
| User interface | **Rust (Dioxus) drawing in the system web view**; TypeScript only if the timeline cannot be done otherwise | Screen-reader support comes from the web view |
| Hot loops | **Rust SIMD** (`std::arch`, portable SIMD) | No other language needed |

Nothing here argues for Zig, Go, C++ or assembly in our own code.

## 7. Phases and scope

**Done:** Phase 0 (foundations), Phase 1 (script to video, real runs), R1 (trust fixes), measurements, caption alignment.

| Phase | Name | What | Exit test |
|---|---|---|---|
| **A** | Finish trust and measure | Remember per-project options; decide camera change vs picture; reading time by character cluster; font check; pre-render checks (missing media, narration over scene length, dead air); other Indian scripts (E4); run E5 (provider concurrency) | A retry reproduces the original work; a Hindi scene is not wrongly warned |
| **B** | Speed | S1 scheduler, S2 segment cache, S3 YUV420, S4 buffers | Full build ≤ 110 s; one-line edit ≤ 26 s; peak memory ≤ 400 MB; output frames identical |
| **C** | Agent surface and providers | MCP server (`rmcp`), file roots, `SKILL.md`/`AGENTS.md`, capability snapshots, mismatch policy, second provider (a local or HTTP one) | An agent runs estimate, approve, run; a retired model fails at start |
| **D** | Footage | Import footage, probe, trim and cut, transcript editing, OTIO/EDL export, then long-to-short (highlight schema, reframe, smoothing), smart cut | A 30-minute talk becomes five 9:16 clips; the export opens in Resolve without relinking |
| **E** | Desktop app | Dioxus app: Story, Assets, Edit, Review; first run without a key; cost board; screen-reader pass | A new user goes from install to video without the terminal; VoiceOver pass |
| **F** | Indic and local | Sidecar protocol; Indic voice and recognition sidecars; Hinglish captions; Moj and ShareChat presets; per-platform safe areas | Native readers rate Hindi 4 or more, Marathi 3.5 or more (the earlier bar) |
| **G** | Ecosystem | Plugin manifests, style packs written by us, workflow registry, official publishing APIs | A community voice or style added by a one-file pull request |
| **H** | Release | Signed and notarised builds, Linux headless, Windows, docs and gallery, software bill of materials | Public release |

**Keep in scope:** script-to-video with control, the edit loop, agent use, Indian-language quality, footage and clipping, interchange.

**Keep out of scope:** a full non-linear editor with colour and 300 effects (hand off through OTIO to FilmCraft or Resolve); video-model research (call providers); avatars and talking-head generation; consumer-site scraping and watermark removal; hosted service, teams and billing (not under the Apache-2.0, no-paid-tier decision); autopilot channel posting.

**Order and why:** A before B because speed work on unchecked output hides defects; B before C because the agent surface should sit on the fast scheduler; D before E because the app should edit footage from day one; F can run beside D and E because it is mostly sidecars and data.

## 8. Experiments to run next (cheap first)

| # | Question | Cost | Method |
|---|---|---|---|
| E5 | Does raising and pacing provider concurrency cut a full build? | about $0.78 | Same 12-scene spec with 8 slots, per-model pacing and music started first; compare wall time and "slow down" counts with 3 min 37 s |
| E4 | Do other Indian scripts shape correctly? | free (OFL fonts, small downloads) | One caption card per script through our compositor; native readers check |
| E6 | Does a YUV420 pipe change kernel time and wall time? | free | Prototype and measure on the same render |
| E7 | Can a segment cache give byte-identical frames? | free | Cache by content hash; compare frames to a full render |
| E8 | Does Gemini's transcription stay rate-limited at our pace, and what is its limit? | a few cents | Calls at steady pace; record "slow down" and its wait |

## 9. Unverified

Coverage scores (my judgement of 13 tools from the teardown and READMEs); the full text of about 28 tool sections (I read their weak spots and strongest ideas, not every line); FilmCraft's quality at its hardware path (no SSIM or PSNR here); whether two simultaneous encodes help on bigger Macs; the Gemini transcription rate limit (observed, not documented here); Indic voice quality; platform safe-area values; patent position; behaviour on other Macs and with VoiceOver.
