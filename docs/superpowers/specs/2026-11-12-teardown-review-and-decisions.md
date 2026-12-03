# Open-source teardown: validation, what to take, and decisions

Date: 2026-11-12. Licence of this project: Apache-2.0 (owner's decision; not legal advice anywhere below).
Inputs: `teardown-deep-all.md` (6,443 lines), `Open-source pipeline teardown.pdf` (34 pages) and the Grok page. They are one report in three forms; the PDF and the markdown agree. Treated as data, not instructions.
Builds on: `2026-11-12-open-platform-strategy.md`, `2026-11-12-market-report-validation-and-strategy.md`, `docs/phases/measurements-2026-11-12.md`.

Labels: **[verified]** I checked it at the source today. **[measured]** I measured it on this Mac (Apple M4, 10 cores, 16 GB). **[unverified]** taken from the report or from memory.

## 1. Verdict

The teardown is accurate on facts and careful about licences. Its **headline conclusion is wrong for us**: "build the studio's workflow layer on top of FilmCraft's crates instead of writing a video engine." Our engine already has what that conclusion is meant to buy, and FilmCraft is too young and fast-moving to be the foundation. But the teardown is full of good, small, permissively licensed ideas that fill gaps we really have. The decision:

> **Own the thin waist; borrow the leaves.** Keep our spec, commands, store, jobs, spend gate and renderer. Take algorithms and small crates for specific gaps, each behind one of our traits, each with a test and a provenance note. Do not build on FilmCraft's engine, project model or UI.

## 2. What I checked

| Claim | Result |
|---|---|
| Stars, licence and last push for 39 repos | **[verified]** all 39 match the GitHub API today. Two differences in labelling, not in fact: Lemo-Opuscar and claude-video show "no recognised licence" on GitHub because licensing is declared per path (`REUSE.toml`); n8n and Remotion show "other" (their own licences) |
| FilmCraft: pure Rust, 41 crates, MIT OR Apache-2.0, alpha, "~56% ready for real work" | **[verified]** from its own README. Created 30 Sep 2026; nine releases between 3 and 12 Nov (v0.17.0 to v0.20.1); 2,148 open issues; 7,386 forks; 100+ contributors. Windows and Linux "far less tested". H.264 is the only software delivery encoder |
| FilmCraft helper crates are reusable | **[verified]** about 45 are on crates.io (for example `filmcraft-h264enc`, `-isobmff`, `-aac`, `-opus`, `-captions`, `-interchange`, `-audio-dsp`), each `MIT OR Apache-2.0`, each **one published version, 0.9.0**, a few dozen to ~1,400 downloads. The repo is at 0.20.1, so the published crates lag the app |
| FilmCraft uses edition 2024, Rust 1.95, `unsafe_code = "forbid"` | **[verified]**. Compatible with our toolchain (1.98.1) and our own lint rule |
| "Devanagari shaping works" (their Hindi caption burn) | **[measured] on our renderer.** A Hindi caption frame from our own output shows conjuncts (ज्वलनशील) and the karaoke highlight correct. So this is not a gap against FilmCraft |
| "FilmCraft exports 1080×1920 at about 85 fps, 1,116 MB peak" | **[unverified]**. Their box was 8-core Linux, CPU only. Ours: 1,748 frames of 1080p in 9.2 s = **191 fps, 500 MB peak** (landscape), 201 fps / 515 MB (vertical), on an M4 with a hardware encoder. **Not comparable** until both run on one machine (experiment E1) |
| FilmCraft CLI "46 MB" | **[measured] ours:** 16.2 MB CLI + 6.2 MB ffmpeg + 6.0 MB ffprobe = 28.4 MB |
| 718 commands, 17-tool MCP server | **[unverified]** (read, not run by me). The official Rust MCP SDK, `rmcp` 3.9.0, is Apache-2.0 with 48 M downloads **[verified]**; FilmCraft uses it |
| MoneyPrinterTurbo stars, MIT, bundles proprietary Chinese fonts | **[verified]** stars and licence; fonts claim **[unverified]** |
| Other tool-by-tool findings (39 cards, ~115k tokens of detail) | **[unverified]**: I read the overview, FilmCraft, ArtCraft, SoundCraft, Lemo-Opuscar, MoneyPrinterTurbo, OpenMontage, ffmpeg-skill, AutoClip and the toolkit sections in full, and skimmed the licence verdicts for the rest |

Internal inconsistencies in the teardown (small): the PDF matrix marks claude-video "idea-only" while the markdown says "copy-ok (MIT)"; counts of "copy-ok / idea-only / avoid" (29 / 7 / 3) do not exactly match the table. I used the stricter reading.

## 3. Why not build on FilmCraft's engine

| | FilmCraft | Our engine |
|---|---|---|
| Size | 326,798 lines of Rust, 41 crates (+ SoundCraft 103,970) | 13.6k source + 6.7k test lines, 14 crates |
| Age and churn | 6 weeks old; 9 releases in 10 days; published crates 0.9.0 while the app is 0.20.1 | Stable interfaces we control |
| Status | "alpha", ~56% ready, self-assessed | Phase 1 exit met on real runs (71 s videos, cost matched estimate) |
| Time base | 254,016,000,000 ticks per second | 705,600,000 flicks per second; FilmCraft's tick is exactly 360× ours, so a bridge is lossless |
| Core idea | A professional non-linear editor; the command registry is the product | A **spec file as source of truth**, per-scene jobs, reuse at $0, cost shown first, hard caps |
| Provider spend control | none in the engine (it is an editor) | `check_budget`, caps, idempotency, approval; tested |
| UI | egui (89k lines); the README makes no accessibility claim | Dioxus on the system web view, chosen for screen-reader support |

Depending on its engine would put a weekly-breaking API under our determinism, spec and spend guarantees, to gain features (304 effects, 70 audio effects, multicam) that a script-to-video studio does not need first. The right relationship is **interoperate** (export our project to OTIO/EDL/FCPXML so FilmCraft or any editor can finish it) and **borrow leaves**.

## 4. Strong points in the teardown, and what we do with each

Verdict key: **Take** = port or depend, with provenance. **Idea** = re-implement from the description, no source copied. **Have** = we already do it. **Skip**.

| Source (licence) | Strong point | Our status | Verdict |
|---|---|---|---|
| MoneyPrinterTurbo (MIT) `subtitle.correct`: align heard words to the script by edit distance and show the **script's** words | We found captions show the heard words, and a Marathi leak/burn mix-up | **Gap, verified today** | **Take** (first) |
| MoneyPrinterTurbo: codec fallback chain, font-coverage check before burning, spring caption animation | Hardware encoder probing and session-level disable; fail before burning tofu | Gap | **Take** |
| Lemo-Opuscar (code MIT; prose CC BY-NC): ASR round-trip check with a numbers guard; reading-time check; render lock; pure-function-of-time frames | TTS errors on numbers are the commonest factual slip | Partial: our heard words give the round trip for free | **Take** the algorithms; **write our own** guides |
| ffmpeg-skill (MIT): uniform tool-result contract, platform presets with safe areas, script-aware wrap, smart cut, MCP generated from the CLI | Best agent ergonomics in the set | Partial (clap CLI exists; no MCP yet) | **Take** contract + presets + MCP-from-CLI; smart cut later |
| ArtCraft (MIT/Apache): draft → estimate → finalize → send; idempotency token; mismatch policy (`PayMoreUpgrade/PayLessDowngrade/ErrorOut`); capability enums | Same shape as our estimate and gate | **Have** the first two; **gap:** mismatch policy, capability snapshots | **Take** the idea (2 items) |
| ArtCraft consumer-session clients, browser-impersonating HTTP, Cloudflare mitigation | Reach paid sites without an API | n/a | **Skip. Never.** Terms-of-service and anti-bot evasion |
| SoundCraft (MIT/Apache): MCP file roots (read and write grants, component-wise path check); voice chain HPF → de-esser → compressor → limiter | Agent can only touch the project folder | Gap | **Take** for MCP; chain later |
| FilmCraft (MIT/Apache): overlapped render/encode with byte-identical output; fixed mux interleave; atomic save + versioned envelope | Same ideas as our ordered frame queue and store | **Have** | Confirm only |
| FilmCraft: R128 loudness, ducking, clean-room encoders/muxers, OTIO/EDL/FCPXML, caption file formats | Strong, tested leaf crates | Loudness **have** (`ebur128`); rest gaps | **Evaluate** by experiment (E2) before depending |
| AutoClip (MIT): One-Euro crop-path smoothing for 9:16; OpenShorts / AI-Youtube-Shorts-Generator (MIT): highlight JSON schema, long-video chunking | Needed for long-to-short | Not built | **Idea/Take**, phase R6 |
| OpenMontage (AGPL): weighted provider score, estimate → reserve → reconcile, tool manifests, stage checkpoints | Best workflow metadata | **Have** estimate + reuse; no scoring | **Idea only. Do not copy a line.** Write our own |
| Remotion, n8n (source-available) | React video; automation | n/a | Integrate as optional user-installed tools only; never bundle |
| Manim CE (MIT): hash-keyed partial-movie cache | Incremental render | Gap; see simulation | **Take** the idea |
| Indic Parler-TTS (Apache lib), IndicConformer (MIT), faster-whisper (MIT) | Local Indic voice and ASR | None (Gemini only) | **Plugin sidecars**, not core |
| edge-tts (LGPL, unofficial Microsoft endpoint) | Free Indian voices | n/a | **Skip as a default**; optional demo plugin at most |
| GPL/AGPL: ComfyUI, LosslessCut, SupoClip, OpenMontage, piper1-gpl | Ideas | n/a | **Idea only**; ComfyUI only over HTTP as a separate process |
| Proprietary fonts, OAuth reuse of consumer sign-ins, dewatermark tools, `ffmpeg-static` | n/a | n/a | **Never ship or copy** |

## 5. Decisions by layer

Each decision has the number or test that backs it.

**L0. Platform.** macOS on Apple silicon first. Our own LGPL FFmpeg 8.0.1 helper with VideoToolbox and AudioToolbox is the default encoder path: 191 fps, 500 MB **[measured]**. Windows and Linux need a software or vendor encoder. Candidates: `filmcraft-h264enc` + `-isobmff` + `-aac` (clean-room, pure Rust, `MIT OR Apache-2.0`), the `openh264` crate (BSD-2-Clause, 2.2 M downloads), or the FFmpeg helper built per platform. **Decision: keep FFmpeg default; run bake-off E2 before choosing the portable encoder.** Patents: Apache-2.0 does not cover H.264/AAC patents. Prefer AV1/VP9/Opus as defaults off-Mac; H.264 by user choice. [unverified, ask a lawyer before any distribution]

**L1. Media IO.** Keep the helper-process design (time and size limits, magic-byte sniffing; finding 7 fixed today). It isolates hostile files and keeps the binary small. Do not adopt FilmCraft's in-process decoders yet: clean-room decoders are "bit-exact on conformance streams but less tested on real phone and camera files" by their own account.

**L2. Time and model.** Keep flicks. If we ever read FilmCraft or EffectCraft projects, convert by 1 tick = 1/360 flick. Keep format 3 (provenance per source) and the versioned envelope.

**L3. Render.** Keep the CPU compositor (tiny-skia + cosmic-text). Add a **segment cache keyed by a hash of scene content** (Manim's idea), see §6. GPU (wgpu) only if E1 shows a large gap.

**L4. Audio.** Keep `ebur128`. Add the voice chain and ducking only when music and voice collide in a real test.

**L5. Jobs and providers.** Add two ArtCraft ideas: a **mismatch policy** (upgrade, downgrade, refuse) and **per-provider capability snapshots** in `data/providers/*.toml`, so a retired model fails at start-up with a clear message, not mid-run (four retired models returned 404 in today's script checks). The second provider adapter is the test of the design (H8).

**L6. Spec and workflow.** The spec file stays the workflow. The report's proposed `workflow.yaml` with stages and approvals duplicates what the spec and gates already do; **defer** it until there is a second workflow type.

**L7. Agent and CLI surface.** One command registry generating the CLI (clap), JSON output and an MCP server on `rmcp` (Apache-2.0). File access limited to project roots with separate read and write grants and a component-wise path check (SoundCraft's idea; its own comment warns it is not a time-of-check-safe boundary, so we also canonicalise at use). Ship `SKILL.md` and `AGENTS.md` written by us.

**L8. UI and design.** Dioxus on the system web view stays. The reasons are unchanged: screen-reader, keyboard and text-scaling support, which toolkits that draw every pixel (egui, Slint, iced) do not yet match. Market-standard layout: media bin, preview, inspector, timeline; for a script-first tool the main path is Story → Assets → Edit → Review and Export. Keep the keyboard map and a parity checklist against Premiere/CapCut menus (SoundCraft's "parity catalogue" idea) as a progress metric, not a copy of names.

**L9. Distribution and operations.** Apache-2.0; `LICENSE`, `NOTICE`, `THIRD_PARTY_NOTICES/`, DCO sign-off, `REUSE.toml` per path (done in this change). Release binaries and a signed notarised app. Pinned model downloads with SHA-256 at a fixed revision (FilmCraft's pattern) for any local model.

**Indic.** Bundled Noto Sans Devanagari renders correctly **[measured]**. Other scripts (Bengali, Tamil, Telugu, Gujarati, Kannada, Malayalam, Gurmukhi, Odia) are **unverified**; shaping depends on the font, so test each (E4). Our reading-time rule counts Unicode scalars; Devanagari combining marks inflate that count, so it likely **over-estimates** Hindi/Marathi reading time. Count grapheme clusters instead and calibrate. Voices: Gemini is the default; local Indic models run as sidecar processes speaking JSON over stdin/stdout, because they are Python/torch and gated on Hugging Face.

## 6. Simulations (from measured inputs)

**Where the money goes** (12 scenes, 72.8 s, real run $0.7808 = estimate **[measured]**):

| Part | Cost | Share |
|---|---|---|
| Pictures (12 × $0.0504, 2K) | $0.6048 | 77.5% |
| Music | $0.0800 | 10.2% |
| Word timings | $0.0600 | 7.7% |
| Speech | $0.0360 | 4.6% |

So **pictures are the cost**; local voice and speech-to-text could save at most 12.3%. A $0 local voice is about quality, language coverage and offline use, not money. The big levers are picture size (1K $0.0336, 2K $0.0504, 4K $0.113) and reusing one picture across scenes.

**Monthly cost for typical creators** (model prices as of today; real prices will move):

| Creator | 2K pictures | 1K pictures |
|---|---|---|
| Shorts: 5 × 60 s a week | $14.39 ($18.18 with three one-scene edits per video) | $10.75 ($13.45) |
| Explainer: 3 × 8 min a week, one picture per scene | $62 | $44 |
| Same, one picture per two scenes | $36 | $27 |

**Render memory.** One 1080p RGBA frame is 8.3 MB, 4K is 33.2 MB. A 512 MiB in-flight budget holds 64 frames at 1080p, 16 at 4K. Measured 500 MB for the whole 1080p process, 887 MB for a ten-minute video earlier. On an 8 GB machine allow at most a quarter of RAM; set the budget to `min(512 MiB, RAM/16)`.

**Edit speed.** Measured one-line edit: 33.2 s, of which the full re-render is about 9.8 s. With a segment cache, only the changed scene's frames plus the audio pass are redone: estimated 9.8 / 12 + 1.5 ≈ 2.3 s, so an edit falls to about **25.7 s (−23%)**. The floor is the provider (about 20 s for a picture). Anything further needs a faster picture path (lower-resolution drafts first), not a faster renderer.

**Adoption budget.** The items in §7 total about 4,800 lines, about 35% of today's 13.6k source lines, spread over many small, separately tested pieces.

## 7. Adoption backlog (ranked by value for gaps we verified, per unit effort)

| # | Item | From (licence) | Lines | Test that proves it |
|---|---|---|---|---|
| T1 | Apache-2.0 housekeeping: `LICENSE`, `NOTICE`, `THIRD_PARTY_NOTICES/`, DCO, `REUSE.toml`, `Cargo.toml` licence | process | docs | `cargo deny` passes; no "proprietary" left |
| T2 | **Show the script's words, use heard words only for timing**; flag scenes where the voice and script differ | MoneyPrinterTurbo (MIT) | 300 | Marathi sample: both known errors flagged; English sample: no false alarm |
| T3 | Reading-time by grapheme cluster, calibrated per script; font-coverage check before burning | Lemo (MIT), MoneyPrinterTurbo (MIT) | 220 | Hindi scene no longer warned "too fast" wrongly |
| T4 | Segment render cache by content hash | Manim CE (MIT), idea | 450 | One-line edit re-render ≤ 3 s; output frames identical to a full render |
| T5 | Codec fallback chain (probe encoder; disable on runtime failure) | MoneyPrinterTurbo (MIT) | 120 | Forced encoder failure falls back and records why |
| T6 | Provider capability snapshots + mismatch policy; second provider adapter | ArtCraft (idea) | 300 + adapter | Retired model name fails at start with the model list |
| T7 | MCP server on `rmcp` from the command registry; file roots; `SKILL.md`/`AGENTS.md` | SoundCraft, ffmpeg-skill (MIT) | 700 | Agent session: estimate → approve → run; path escape attempts refused |
| T8 | Platform presets as data with safe areas and loudness (include Moj, ShareChat) | ffmpeg-skill (MIT) | 150 | Preset values checked against each platform's own page |
| T9 | OTIO / EDL / FCPXML export | FilmCraft interchange (reference) | 600 | Opens in Resolve and Kdenlive with no relinking, cuts within one frame |
| T10 | Sidecar protocol for local voice/ASR (JSON in, JSON out, health check, declared cost and RAM) | our design | 400 | Stand-in sidecar passes; a gated model is never auto-downloaded |
| T11 | Long-to-short: highlight schema, chunking, crop-path smoothing | OpenShorts, AutoClip (MIT) | later | R6 |
| T12 | Smart cut (GOP-aware) | ffmpeg-skill (MIT) | 1,500 | later |

Every ported item gets a header: `Derived from <repo> (<licence>), <path>, commit <sha>. Modified.` and a line in `THIRD_PARTY_NOTICES/`. For ideas re-implemented from a description, a one-line "idea from" note, no notice file needed.

## 8. Experiments

| # | Question | Method | Adopt / drop |
|---|---|---|---|
| E1 | Is our renderer as fast as FilmCraft's on the **same** machine? | Build FilmCraft v0.20.1 CLI here; export a comparable 72.8 s 1080p job; compare fps, peak RSS, output checks | If FilmCraft is ≥1.5× faster at ≤ our memory, study its render path (wgpu, batching). Does not change the decision to keep our engine |
| E2 | Is a pure-Rust encode path good enough off-Mac? | Scratch harness depending on `filmcraft-h264enc`, `-isobmff`, `-aac` 0.9.0 and on `openh264`; feed our frames; measure fps, memory, SSIM against the VideoToolbox output, file size | Adopt as the portable fallback if ≥ 24 fps at 1080p, SSIM ≥ 0.97, size within ±20%. Otherwise per-platform FFmpeg |
| E3 | Does T2 catch real Indic errors? | Implement T2; replay the Hindi and Marathi samples and an English sample | Success: 2 of 2 known Marathi errors flagged, 0 false alarms on English |
| E4 | Do other Indian scripts shape correctly? | Render one caption card per script with Noto fonts through our compositor; native readers check | Any wrong conjunct blocks claiming support for that script |

## 9. Compliance procedure for reuse

1. Before porting, record source repo, path, commit, licence in `THIRD_PARTY_NOTICES/<name>.md`.
2. MIT/BSD: keep the notice. Apache-2.0 sources: also carry their `NOTICE` text (§4d) and mark our changes (§4b).
3. **No copying** from GPL, AGPL, CC BY-NC prose, or repos without a licence file (Remotion skills, IndicF5 fork). Re-implement from the behaviour only.
4. Weak copyleft (LGPL, MPL-2.0) only as unmodified dependencies.
5. Model weights are never committed; downloads are pinned and need the user's own acceptance where gated.
6. `cargo deny` licence allow-list stays in CI; add a check that every file with a "Derived from" header has a notice entry.

## 10. Risks and open items

| Risk | Handling |
|---|---|
| FilmCraft's pace makes any dependency a moving target | Only pinned crates.io versions, behind our traits, optional, bake-off first |
| Published FilmCraft crates have very few downloads (dozens to ~1,400) | Little outside validation; our own test corpus decides |
| Patent exposure for H.264/AAC (Apache-2.0 does not cover it) | OS encoders on Mac; AV1/VP9/Opus defaults elsewhere; legal advice before distributing |
| We copy by accident | Provenance headers and the CI check (§9) |
| Teardown facts tagged "read" were never run | Treated as hypotheses; each adoption has its own test |
| Local Indic models are heavy and gated | Sidecars, opt-in, never auto-downloaded |

**Not verified:** FilmCraft's own speed and memory claims; the contents of the ~30 tool sections I only skimmed; platform safe-area values; Indic scripts other than Devanagari; patent position; whether `filmcraft-*` 0.9.0 crates build and work as a set outside their workspace.
