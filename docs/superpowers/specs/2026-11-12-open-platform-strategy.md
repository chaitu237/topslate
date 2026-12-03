# Open-source creator platform: strategy, architecture and lifecycle

- **Date:** 2026-11-12
- **Status:** Proposal for the owner's review. Nothing here is approved, and nothing is implemented from it. It does not select a licence, publish anything, or spend money.
- **Reads with:** the approved design (`2026-11-11-opuscraft-rust-engine-design.md`), the decision log (D-121 supersedes the paid-product assumptions), and the independent review in `docs/research/codex-independent-review-2026-11-12/`.
- **Evidence labels used throughout:** **[verified]** = checked today at source (GitHub API, raw files, or by running code). **[reproduced]** = failed in a test I ran against the current code. **[knowledge]** = from my background knowledge, not checked in this session; verify before relying on it. **[judgement]** = my recommendation.

## 1. The answer in one page

**[judgement]** An open-source project with no revenue and a small team cannot out-build Adobe, Canva or ByteDance feature by feature, and should not try. It can win a different game: **be the open, local-first, scriptable, agent-native creator platform whose engines are already free on GitHub**. Own what big apps cannot or will not offer, and adopt everything else.

- **Own (the differentiators):** the creator workflow (brief → research → script → assets → edit → review → publish) with durable jobs, approvals and provenance; the typed command API that the app, the command line and AI agents all share; local-first AI orchestration behind provider interfaces; multilingual quality (Marathi and Hindi as first-class, not an afterthought); open template, caption-style and recipe packs that anyone can contribute by pull request; projects that live in plain files and work with Git.
- **Adopt (do not rebuild):** codecs and containers, the general editing engine, colour, effects, vector and text rendering, speech recognition, local models, interchange formats, signing and provenance.
- **Prove before committing:** whether the editing engine is ours or FilmCraft's. [verified] FilmCraft is a pure-Rust professional editor under MIT OR Apache-2.0 with its own CLI and MCP server, in alpha (self-rated about 56% "ready for real work"). Its time unit converts exactly into ours, so we can compare the two on the same fixture without a rewrite.

**What changes from the current plan:** the old phase 2 (a desktop app on the generative pipeline) is premature. The new order is: make the engine trustworthy (eight code findings reproduced), decide build-versus-adopt by measurement, add a real offline path with the user's own footage, then the accessible desktop app, then intelligence and ecosystem. Section 8 has the roadmap.

## 2. What I validated myself

### 2.1 The review's code findings, against the current code (`main` at `545b827`)

Throwaway probe tests, since deleted; the working tree contains only your uncommitted review files.

| # | Finding | Result | Where |
|---|---|---|---|
| 1 | A hand edit to `video.spec.md` is lost on the next script edit | **[reproduced]** | `studio-store/src/store.rs:217` rewrites the file from the cached spec. The new `sync_spec` covers pipeline entry points, not `ProjectStore::apply` |
| 2 | Narration changes leave the old voice and captions, unflagged | **[reproduced]** | A fresh engine rendered successfully with the old voice |
| 3a | Parallel jobs can pass a project spend cap | **[reproduced]** | 11 of 24 jobs passed a cap that holds 10; `studio-jobs/src/runner.rs`: the project cap reads stored spend, not in-flight spend |
| 3b | Two ledger instances lose spending updates | **[reproduced]** | 400 recorded of 600; `studio-jobs/src/ledger.rs` locks per instance, not per file |
| 4 | A provider can bill, then the program loses the result | **[judgement]** confirmed by design | The window is the whole call, not milliseconds |
| 5 | The loudness check accepts any peak above −1.5 dBTP | **[verified]** by reading | `studio-export/src/check.rs:91-95`; also `encode.rs:136` names the file before the verdict. No bad output observed because the gain stage limits the peak |
| 6 | Reuse ignores the provider and whether the file still exists | **[reproduced]** | A deleted picture was "reused" 13 of 13, then rendering failed |
| 7 | The helper time limit is not hard | **[reproduced]** | A 1-second-limit read was still blocked after 8 seconds |
| 8 | The upgrade backup can miss committed data | **[reproduced]** | `studio-store/src/migrate.rs:61-64` ignores whether the checkpoint succeeded |
| 9 | One provenance record per content hash | **[reproduced]** | `INSERT OR IGNORE` in `assets.rs` |
| 10 | Accessibility is unproven | agreed, untested | The preview spike used scripted key events and no VoiceOver |

Also found while probing: the "narration too fast" warning can read "lasts 6.5 s but needs about 6.5 s" because of rounding.

### 2.2 The GitHub landscape (58 repositories retrieved 2026-11-12)

The full table is in Appendix A. Findings that drive the strategy:

- **[verified]** Every layer has a permissively licensed Rust option, or a permissive C/C++ library with a stable interface: Symphonia (MPL-2.0), wgpu, vello, resvg, cosmic-text, tiny-skia (Apache/BSD), Dioxus, Tauri, egui (Apache-2.0), iced (MIT), AccessKit (BSD-3), whisper.cpp, llama.cpp, stable-diffusion.cpp, mlx (MIT), candle (Apache-2.0), sherpa-onnx (Apache-2.0), ort (Apache-2.0), c2pa-rs (MIT and Apache-2.0).
- **[verified]** The open editors people know are **GPL**: Kdenlive, Shotcut, Olive (also last pushed 2024-12), Flowblade; OpenShot's library is LGPL-3.0. MLT, the framework under Kdenlive and Shotcut, is LGPL-2.1. They are valuable as ideas and as optional user-installed tools, but cannot be linked into a permissive core.
- **[verified]** The Craft family (`storytold/*`: FilmCraft, SoundCraft, EffectCraft, ArtCraft) is Apache-2.0 on the GitHub API, all Rust, all pushed 2026-11-12. FilmCraft's README says MIT OR Apache-2.0.
- **[verified]** Not usable in a permissive core: Remotion (company licence for larger for-profit entities; not OSI), Slint (GPLv3, a royalty-free proprietary licence, or commercial; it is not permissive), Piper (GPL-3.0), and anything under PolyForm Noncommercial (AutoVio, per the review).
- **[verified]** Three notes on maintenance: `whisper-rs` is archived; Olive's last push was 2024-12-05; `opencut` (98k stars, MIT) was last pushed 2026-09-24.

### 2.3 FilmCraft and its libraries, read at source

- **[verified]** Alpha: "Feature breadth ~86%; Ready for real work ~56%" (its own measurement, 2026-10-10). Biggest gaps it lists: speed on large footage, no native `.prproj` import, no plugin hosting, software export is H.264 only, little testing of real-world camera files, and Windows and Linux get less testing than macOS.
- **[verified]** Pure Rust with its own decoders (H.264, H.265, VP9, AV1, AAC, containers), "no GPL or LGPL code; ffmpeg only as an external test oracle"; macOS, Windows, Linux and browser (WebAssembly).
- **[verified]** Interchange it already supports: EDL, FCP7 XML, FCPXML, OTIO, AAF, OMF.
- **[verified]** Control surfaces: MCP server, control channel, command-line interface. Its own agent document states the headless MCP server has **no folder-confinement flags**: the review was right that it cannot be exposed to an agent unrestricted.
- **[verified]** Its low layers are a separate repository, `craft-libs` (MIT file present): a Cargo workspace consumed by git revision, including a pure data contract for AI (`craft-ai-core`: connections, models, requests, jobs, consent).
- **[verified by running code]** **Its time unit is exactly 360 times ours.** 254,016,000,000 ticks per second against 705,600,000 flicks per second. Every frame rate we support (24, 25, 30, 48, 50, 60, and 24000/1001, 30000/1001) and both sample rates (44,100 and 48,000 Hz) divide exactly in both units. Conversion between the two engines is lossless integer multiplication, which makes a head-to-head comparison and an adapter cheap.
- **Not verified:** that its crates are stable enough to depend on, that its numbers hold on this Mac, and anything about its runtime behaviour. The review's own limits apply to me too.

### 2.4 What I did not verify

Standards named in section 7 are from my knowledge. The Craft claims beyond the files above, the competitor feature claims, GitHub Actions free-tier limits, Apple's fee, and codec patent positions were not checked. Four repositories could not be retrieved because the API quota ran out or the repository had moved (revideo, tiny-skia's old address, cargo-dist, cyclonedx-rust-cargo). No model's Marathi capability was tested.

## 3. Position: what "compete with big apps" can mean

| Where big apps are strong | Can open source match it? | Route |
|---|---|---|
| Polished, discoverable UX | Slowly; needs design discipline, not money | Accessibility-first, task-based UI; user testing with volunteers |
| Cloud AI (video generation, avatars) | No, and should not pretend to | Provider-neutral interfaces; local models where they fit 16 GB; cloud only as an opt-in the user pays for |
| Huge template libraries | Yes, over time, through contribution | Packs as data in a repository: low barrier, no code |
| Real-time collaboration | Not early | Plain-file projects that work with Git and any synced folder; defer live collaboration |
| Mobile apps | Not early | Out of scope |
| Distribution and brand | Slowly | GitHub Releases, Homebrew, `cargo install`; demos that people can reproduce |

| Where open source can win | Why big apps will not follow |
|---|---|
| **Local-first and private:** no account, no watermark, no upload | Their business model needs accounts and credits |
| **Scriptable and agent-native:** one typed command API behind the app, the CLI and MCP; agents propose, humans approve | Closed products expose little, and charge for what they expose |
| **Inspectable and portable:** open formats, OTIO and FCPXML out, plain-text projects | Lock-in is their moat |
| **Multilingual by design:** Marathi, Hindi and mixed-script captions as first-class | Big apps optimise for the largest markets first |
| **Provenance and rights built in:** every asset records its source, model, licence | Rarely a priority for them |
| **Extensible:** recipes, caption styles, camera moves, effects as packs and sandboxed plugins | Their ecosystems are gated |

**Non-goals (stated so scope stays honest):** feature parity with Premiere or Resolve; avatar and voice-cloning products; hosting a service; a mobile app; anything that needs a server we run.

## 4. Architecture: layers, and what to adopt at each

**Principle: a thin waist.** Everything above talks to the engine through one typed command API and a small set of capability interfaces; everything below can be swapped. That is what lets us adopt FilmCraft, ffmpeg, whisper.cpp or a cloud model without rewriting the product.

```
L9  Ecosystem        packs (templates, caption styles, recipes, camera moves) · plugin SDK · docs · samples
L8  Publish/interop  YouTube and file drop · OTIO / FCPXML / EDL / SRT / VTT · C2PA provenance
L7  Interfaces       desktop app · CLI · MCP server · (later) web/WASM viewer          ← all use L6's command API
L6  Orchestration    typed commands + undo · jobs, approvals, spend/resource policy · pipeline gates · scheduler
L5  Intelligence     research · script · image · speech · transcription · music · analysis (shots, faces, silence)
                     behind capability traits: cloud providers  |  local processes  |  stand-ins
L4  Audio            mixer · ducking · loudness · (adopt) DSP, plugin hosting later
L3  Render           compositor (CPU reference + GPU fast path) · text · vector · motion · effects · colour
L2  Media IO         probe · decode · encode · proxies · caches · hostile-file budgets
L1  Project model    exact time · timeline · scenes · markers · assets · provenance · spec file · store · migrations
L0  Foundations      workspace · build · CI · licensing · supply chain · secrets · logging
```

### 4.1 Adopt, wrap, build or interop: per layer

| Layer | We have | Candidates (verified licence) | Recommendation | Boundary |
|---|---|---|---|---|
| L1 model | Exact time, commands with inverses, SQLite store, spec file (phase 0) | `craft-libs` time and timeline types (MIT) | **Build and keep.** This is the workflow's backbone. Add lossless conversion to FilmCraft ticks (×360) | Project format + OTIO |
| L2 media IO | FFmpeg as a helper process, own LGPL build | Symphonia (MPL-2.0, audio decode); `craft-libs` pure-Rust codecs (MIT); FFmpeg (LGPL/GPL mix); openh264 (BSD-2, patents separate) | **Wrap now, evaluate replacement.** Keep the process boundary; test craft-libs decoders on real footage as a no-FFmpeg path, which also removes the LGPL bundling question | `MediaBackend` trait |
| L3 render | CPU compositor (tiny-skia, cosmic-text) | wgpu, vello, resvg (Apache-2.0); dotlottie-rs (MIT); FilmCraft and EffectCraft renderers | **Build the compositor for generated media; adopt for footage finishing.** Keep a CPU reference and compare any GPU path against it | `Compositor` trait |
| L3 editing | Scenes of stills with camera moves | **FilmCraft (MIT OR Apache-2.0, alpha)**; MLT (LGPL, process only) | **Decide by measurement (section 8, R2).** Two honest outcomes: embed or call FilmCraft for footage editing, or extend ours | Typed commands + OTIO |
| L4 audio | Mixer, ducking, EBU R128 | SoundCraft (Apache-2.0, holds decoded audio in memory per its own doc); `ebur128` (have) | **Build the simple mixer; evaluate SoundCraft for long sessions.** Measure memory before embedding | Mix plan + stream |
| L5 cloud AI | Gemini, stand-ins, spend caps | Any API | **Keep as an optional adapter**, off by default under D-121 | `Providers` traits |
| L5 local AI | None | whisper.cpp (MIT), llama.cpp (MIT), Ollama (MIT), stable-diffusion.cpp (MIT), mlx (MIT), candle (Apache-2.0), sherpa-onnx (Apache-2.0), ort (Apache-2.0) | **Add a "local process" adapter**: speak to a local binary or a loopback server. No model ships in the repo. Marathi quality is unverified for every model | Capability traits + model registry |
| L6 orchestration | Jobs, caps, pipeline, CLI (phase 1) | craft-ai-core (contract, to read) | **Build.** Fix the eight findings first | `studio-api` |
| L7 desktop | Spike only | **Dioxus** (Apache-2.0); Tauri (Apache-2.0, web UI); egui and iced; AccessKit (BSD-3); Slint (not permissive) | **Dioxus remains the leading option, decided by a real VoiceOver spike.** A web view exposes ARIA to VoiceOver natively, a real advantage over native renderers that depend on AccessKit's maturity | `studio-api` only |
| L7 agents | CLI | MCP Rust SDK (licence field returned `NOASSERTION`; check the file) | **Build an MCP server with root confinement enforced in our code and read-only by default** | Typed proposals |
| L8 interchange | None | OTIO (Apache-2.0); FilmCraft's interchange crate | **Adopt OTIO first**, then FCPXML/EDL with an explicit support matrix | Files |
| L8 provenance | Self-signed label only | c2pa-rs (MIT and Apache-2.0) | **Adopt**; claim "signed" only when a real signature validates | `Provenance` trait |
| L9 packs | Data files in `data/` | n/a | **Build the format**; license packs CC0 or CC-BY | Pack manifest |

### 4.2 The "apps" in the platform

| Deliverable | Purpose | Stack | Needs | Tests |
|---|---|---|---|---|
| Engine crates | The library everything uses | Rust | Command API, model, store, jobs | Unit, property, golden media |
| `studio` CLI | Dev surface and automation | Rust, clap | Stable JSON output, exit codes | End-to-end with stand-ins |
| MCP server | Agent access | Rust, MCP SDK | Confinement, proposals, audit log | Hostile-input and escape tests |
| Desktop studio | Creator interface | Rust, Dioxus (to confirm) | Accessible timeline, preview path | Keyboard, VoiceOver, 200% scale |
| Pack registry | Templates and styles | Git repository of data | Manifest, licence check, previews | Schema and render checks in CI |
| Plugin SDK | Extension | WASM sandbox | Capability grants | Isolation tests |
| Docs site | Learning | Markdown, GitHub Pages | Diátaxis structure | Link and sample checks |
| Release tooling | Distribution | GitHub Actions | Provenance, checksums, notices | Dry-run releases |

## 5. Licence and legal strategy

**[judgement, not legal advice]** Recommend **Apache-2.0 OR MIT** for the project's own code: it matches FilmCraft, ArtCraft, vello and wgpu, gives users an explicit patent grant, and lets code move between these projects. Alternatives and their trade-offs: AGPL would prevent closed hosted forks but would block many adopters and deter contributors; GPL would allow reuse of GPL editors but would make the Craft libraries a one-way street. This is your decision, and a qualified reviewer should confirm compatibility before a `LICENSE` file is added. The repository currently says `LicenseRef-Proprietary` and has no `LICENSE`, `COPYING` or `NOTICE` file, so it must not be called open source yet.

| Class | Licences | Policy |
|---|---|---|
| Green | MIT, Apache-2.0, BSD-2/3, ISC, Zlib, Unicode, MPL-2.0 | May be linked. `cargo deny` allow-list (already enforced) |
| Amber | LGPL-2.1+/3 (FFmpeg, MLT, libopenshot) | Process boundary or dynamic link with relinking possible; exact build recorded; notices shipped |
| Red | GPL and AGPL (Kdenlive, Shotcut, Olive, Flowblade, Piper, Slint's GPL option) | Never linked into the core. A user may install such a tool and we may call it as a separate process. Read for ideas only; adopt the clean-room rule FilmCraft publishes in its `AGENTS.md` |
| Excluded | Non-OSI or restricted (Remotion, PolyForm, non-commercial model weights) | Not in the core or default packs |

Further rules: a **model registry** records each model's code licence, weight licence, size, hash, and languages, kept separate from the software licence; the **REUSE** convention puts an SPDX header on every file; bundled fonts, icons and samples carry their own recorded licences (the two fonts we ship are OFL-1.1); trademark policy for the product name once chosen, and respect for the "ArtCraft" marks, which FilmCraft says are not covered by its licence; **codec patents are separate from copyright licences** and need jurisdiction-specific advice before binaries that encode or decode H.264, HEVC or AAC are distributed. Our earlier FFmpeg note was too categorical in both directions; the helper-process boundary and the actual distribution matter, and the LGPL build is a candidate, not a clearance.

## 6. Capability map against the apps people compare us to

Tiers: **Have** (built in phase 1), **Adopt** (route to an open engine), **Build** (our differentiator), **Defer**.

| Journey | Compared with | Today | Route |
|---|---|---|---|
| Idea → researched script → AI media → finished video | Faceless-video tools | **Have** (verified live: 71 s, both shapes, $0.78) | Keep; make local models optional |
| Quick social edit of your own footage | CapCut | Missing | **Adopt** an engine for editing; **Build** captions, templates, reframing workflow |
| Auto captions in the user's language | CapCut, Descript | Estimated or Gemini timings | **Adopt** whisper.cpp or sherpa-onnx; measure on Marathi first |
| Long video → short clips with reasons | OpusClip | Missing | **Build** selection and review UI; **Adopt** transcription and scene-change detection |
| Edit by editing text | Descript | Word timings stored | **Build** on the command API |
| Brand kit, templates, design | Canva | Data files only | **Build** pack format; **Adopt** vector and Lottie rendering |
| Professional finishing and handoff | Premiere, Resolve | Missing | **Interop** via OTIO and FCPXML with a written support matrix; **Defer** parity |
| Audio mix, ducking, loudness | Audition | **Have** (basic) | Evaluate SoundCraft for long sessions |
| Publish with disclosure | Scheduling tools | Missing | **Build** YouTube first; **Adopt** c2pa-rs |
| Agent automation | Few have it | CLI only | **Build** MCP with proposals and approvals |
| Avatars, dubbing, voice cloning | HeyGen and others | Missing | **Defer**, with a consent policy first |

## 7. Lifecycle: product (PDLC) and software (SDLC) standards

Standards below are **[knowledge]**; I did not re-verify them this session.

### 7.1 Product lifecycle for an open project

| Stage | Artefacts | Exit test | Open-source specifics |
|---|---|---|---|
| **Discover** | Personas, jobs-to-be-done, competitor and GitHub landscape (this document), a source ledger that counts discovered, screened and fully read sources separately | A problem statement and a non-goals list the owner signs | Name real alternatives honestly; credit upstream |
| **Define** | Vision and principles, outcome roadmap, resource budgets, licence decision, governance model | ADRs recorded; one north-star metric | North star: **time from a clean install to a publishable video with no account and no key** |
| **Design** | Task-based UX flows, accessibility spec (WCAG 2.2 AA; EN 301 549 as the European reference), plain-language error copy, API design with versioning, threat models, data and migration design | Design review; accessibility acceptance written before code | Design in public: RFCs as pull requests |
| **Build** | See 7.2 | Definition of done met | Small, reviewable pull requests; good-first-issue labels on data packs |
| **Validate** | Golden-media suite, usability sessions with volunteers, VoiceOver pass, security review, performance budgets | Release criteria below | Volunteers, not paid panels; record findings publicly |
| **Release** | Release checklist, changelog, notices, bill of materials, signed checksums, docs | Reproducible from a tag | Source release first; notarised binaries are optional (Apple lists a USD 99 yearly fee, per the review; unverified here) |
| **Operate and learn** | Issue triage, discussions, security advisories, opt-in crash reports, no telemetry by default | Response targets met | Support expectations stated honestly; bus factor tracked |
| **Evolve and sustain** | Roadmap review each release, deprecation policy, dependency refresh, optional sponsorship | Health metrics reviewed | Funding is optional and never gates features |

**Product metrics (no tracking required):** clean-install-to-video success rate (measured in usability sessions and a scripted CI "first run" test), exports passing their own checks, crash-free rate from opt-in reports, memory and speed against budgets in CI, issues closed per release, and contributor count with at least one merged pull request.

### 7.2 Software lifecycle

| Concern | Practice and standard | In this repository now | Gap |
|---|---|---|---|
| Process | Trunk-based development, short branches, required checks, Definition of Ready and Done | Done criteria in the design; branches per phase | No remote, no pull-request rules |
| Requirements and quality model | User stories with acceptance tests; non-functional requirements from the **ISO/IEC 25010** model (functional suitability, performance efficiency, compatibility, usability, reliability, security, maintainability, portability) | Budgets in the design (memory, speed) | Several budgets unmeasured (idle memory, edit latency) |
| Architecture | C4-style diagrams, ADRs, enforced layering | Decision log D-001…; crate layering by dependency | No automated layering check |
| Code quality | Formatting, lints as errors, `unsafe` forbidden, SemVer, MSRV policy, `cargo-semver-checks` for public crates | `scripts/check.sh` enforces format, clippy, tests, deny | No MSRV policy; no API-stability check |
| Testing (concepts from **ISO/IEC/IEEE 29119**) | Unit, property, golden frames, fuzzing at every parser (spec, probe output, schema checker, subtitles, helper output), performance regression, accessibility, end-to-end | 241 tests; property tests; golden frames; end-to-end CLI tests | No fuzzing; no CI-run performance budget; no real-footage fixtures |
| Security (**NIST SSDF**, **OWASP ASVS** for the app and API) | Threat model per trust boundary (imported files, providers, MCP, plugins, the helper process), STRIDE walk-through, least privilege | Keychain-only keys, redaction, host allow-list, no redirects, helper limits | No written threat model; MCP not built; symlink and root policy undefined; findings 1 to 9 open |
| Supply chain (**SLSA**, **OpenSSF Scorecard**, **CycloneDX/SPDX**) | Locked dependencies, `cargo-deny`, `cargo-vet`, SBOM per release, provenance attestation, signed artefacts, dependency review on pull requests | `cargo deny` runs; Cargo.lock committed | No SBOM, provenance, vet, scorecard |
| Accessibility (**WCAG 2.2 AA**, VoiceOver) | Automated checks plus a manual screen-reader script per release; output accessibility (captions, contrast) | Output side done: captions, contrast band, safe zones | App side unbuilt; spike unmeasured |
| Documentation (**Diátaxis**) | Tutorials, how-to guides, reference, explanation; 60-second quickstart | Design, plans, decision log, notes | No user guide, no quickstart |
| Release management | SemVer, Keep-a-Changelog, tags, release notes, checksums, provenance | None | Everything |
| Compliance | REUSE headers, NOTICE, third-party list, model registry | Font licences kept; `deny` licence list | No project licence; no REUSE; no registry |
| Governance (community health files) | `LICENSE`, `README`, `CONTRIBUTING`, `CODE_OF_CONDUCT`, `SECURITY.md`, issue and pull-request templates, DCO sign-off (lighter than a CLA), RFC process, maintainers file | None | All of it, once a licence is chosen |
| Observability and operations | Structured logs per job (have), a "copy diagnostics" action, no telemetry | Per-job logs, redaction | Diagnostics bundle |

**CI/CD on public GitHub [knowledge; verify free-tier terms]:** on every pull request: format, clippy, tests on macOS arm64 and Linux, `cargo deny`, dependency review, golden-media comparison (the FFmpeg build cached as an artefact); nightly: long-run memory and speed budgets (`scripts/measure-long.sh` is the seed), fuzz smoke, a clean-install "first run" test; weekly: OpenSSF Scorecard; on tag: build, checksums, SBOM, provenance attestation, release notes. Distribution at zero cost: GitHub Releases, a Homebrew tap, `cargo install`.

## 8. Roadmap (outcomes, not dates)

Effort sizes are relative: S (days), M (weeks), L (a month or more). Budgets use the design's baseline machine (M4, 16 GB).

| Step | Outcome | Acceptance | Depends on | Size |
|---|---|---|---|---|
| **R1. Trustworthy engine** | Findings 1 to 9 fixed, each with a permanent regression test (the probes become tests). Stale-media tracking from input digests; one shared transactional spend ledger; hard helper deadlines; backup via the SQLite backup API; verifier that fails on any peak above the ceiling plus tolerance; reuse checks provider and file existence; separate acquisition records | All probes pass; no live spend; `scripts/check.sh` green | none | M |
| **R2. Decide by measurement** | A matched, rights-cleared fixture (about 10 minutes, mixed H.264 and PCM, titles, narration, captions, portrait and landscape) run through our engine and through FilmCraft (CLI or crates), plus a dependency and licence audit of every candidate | A written decision: embed, wrap, interoperate, or extend ours. Scored on measured edit semantics, undo and reopen, A/V sync, peak combined memory, 1080p speed, failure behaviour, licences. Costs nothing | R1 recommended, not required | M |
| **R3. Offline creator path** | No key, no account: import the user's own video, audio and pictures; trim, split, reorder; captions from the user's script or a local speech model; voice from a user recording; music; both shapes; reopen and undo | Fixture in and out on a clean machine, peak combined memory under 1.5 GB, 1080p export at least real-time, project survives a forced quit. Hostile-file tests (truncated, huge, symlink, wrong type) pass | R2 | L |
| **R4. Accessible desktop app** | The studio interface on the same command API | Install to export without a terminal; every control reachable by keyboard; VoiceOver pass on the real timeline; 200% text; edit applied under 50 ms; start under 2 s | R3 | L |
| **R5. Open-source readiness** | Licence chosen; `LICENSE`, `NOTICE`, REUSE headers, SBOM, CI on GitHub, governance files, threat model, user guide | A stranger can build from source, run the first-run test and file a useful issue. Needs your licence decision and a repository | R1; licence decision | M |
| **R6. Intelligence and repurposing** | Local transcription and optional local voice; long-to-short with reviewable reasons; transcript editing; reframing; local-model registry | Marathi and English word-error and timing measured on a rights-cleared fixture; every model's licence recorded | R3 | L |
| **R7. Ecosystem** | Pack format and registry, plugin SDK (sandboxed), MCP server with proposals and approvals, YouTube publishing with disclosure and real C2PA signatures | An agent using only the skills pack produces a valid spec; a contributed pack renders in CI; an unsigned file is never labelled signed | R5 | L |
| **R8. Reach** | Linux and Windows builds, browser viewer | Same fixtures pass on each platform in CI | R4, R5 | L |

R5 can start in parallel with R2 to R4 as soon as a licence is chosen, because most of it is files and CI.

## 9. Risks

| Risk | Likelihood and impact | Response |
|---|---|---|
| FilmCraft is alpha and controlled by one team; its crates change | High likelihood, medium impact | Depend through our own traits and OTIO, pin by revision, keep the native path working, contribute fixes upstream |
| Too few contributors | High, high | Make contribution cheap (data packs, fixtures, docs); keep the core small by adopting; publish a clear roadmap |
| Licence and patent exposure (codecs, models, fonts, trademarks) | Medium, high | Licence classes above, model registry, REUSE, jurisdiction-specific advice before binaries ship |
| "AI slop" perception and platform policies (originality rules, disclosure) | Medium, high | Human review gates; provenance and disclosure; honest messaging that a render passing its checks is not a quality or monetisation guarantee |
| Agent automation abuse (prompt injection, path escape, spend) | Medium, high | Read-only by default, typed proposals, enforced roots at the filesystem boundary, separate gates for spend, write, upload |
| Accessibility claimed but not delivered | Medium, high | Acceptance written first; VoiceOver pass is a release gate |
| Local models do not fit 16 GB or lack Marathi quality | High, medium | Optional; measured before any default; cloud remains opt-in |
| Scope creep toward "everything" | High, high | Capability map tiers, non-goals, one measured journey per release |

## 10. Decisions needed from the owner

1. **Order:** trust fixes (R1), then measurement (R2), then the offline path (R3), then the app (R4). Or reorder.
2. **Licence** (section 5), and whether a public repository is created, and when.
3. **Engine stance:** commit now to adopting FilmCraft for footage editing, or hold until R2's measurements.
4. **Default provider posture** under D-121: the real provider stays opt-in; confirm.
5. **Output-check policy:** may a file that fails a check keep its final name? Recommended: no.
6. **Product name** and trademark clearance.
7. **FFmpeg distribution** for a public release: bundle our LGPL build, require a user-installed copy, or use a pure-Rust decode path where it is proven; plus whether to obtain codec-patent advice.
8. **Marathi priority:** treat Marathi and Hindi as release gates for captions and voice, or as later goals.

## Appendix A. GitHub survey, 2026-11-12 [verified via the GitHub API]

Licence is the SPDX identifier GitHub reports; `NOASSERTION` means GitHub could not classify it (mixed or custom terms, read at source where noted in section 2). Stars and last push are as returned. Four are missing because of an API rate limit or a repository move; they are listed under the table.

| Layer | Repository | Licence | Stars | Last push | Language | Note |
|---|---|---|---|---|---|---|
| media core | FFmpeg/FFmpeg | NOASSERTION | 67,115 | 2026-11-12 | C |  |
| media core | mltframework/mlt | LGPL-2.1 | 1,875 | 2026-11-12 | C |  |
| media core | pdeljanov/Symphonia | MPL-2.0 | 3,481 | 2026-11-08 | Rust |  |
| media core | zmwangx/rust-ffmpeg | WTFPL | 2,025 | 2026-11-11 | Rust |  |
| media core | cisco/openh264 | BSD-2-Clause | 6,170 | 2026-10-22 | C++ |  |
| media core | xiph/rav1e | BSD-2-Clause | 4,165 | 2026-11-06 | Assembly |  |
| editors | KDE/kdenlive | GPL-3.0 | 6,092 | 2026-11-12 | C++ |  |
| editors | mltframework/shotcut | GPL-3.0 | 15,659 | 2026-11-12 | C++ |  |
| editors | olive-editor/olive | GPL-3.0 | 9,156 | 2024-12-05 | C++ |  |
| editors | OpenShot/openshot-qt | NOASSERTION | 6,770 | 2026-11-10 | Python |  |
| editors | jliljebl/flowblade | GPL-3.0 | 3,107 | 2026-11-12 | Python |  |
| editors | AcademySoftwareFoundation/OpenTimelineIO | Apache-2.0 | 2,073 | 2026-11-10 | C++ |  |
| programmatic video | remotion-dev/remotion | NOASSERTION | 72,703 | 2026-11-12 | TypeScript |  |
| programmatic video | opencut-app/opencut | MIT | 98,179 | 2026-09-24 | TypeScript |  |
| programmatic video | mifi/editly | MIT | 5,609 | 2025-05-12 | TypeScript |  |
| programmatic video | Zulko/moviepy | MIT | 15,140 | 2026-08-26 | Python |  |
| programmatic video | heygen-com/hyperframes | Apache-2.0 | 83,234 | 2026-11-12 | TypeScript |  |
| programmatic video | veedstudio/open-edit | Apache-2.0 | 1,798 | 2026-11-11 | TypeScript |  |
| craft | storytold/filmcraft | Apache-2.0 | 18,118 | 2026-11-12 | Rust |  |
| craft | storytold/soundcraft | Apache-2.0 | 4,297 | 2026-11-12 | Rust |  |
| craft | storytold/effectcraft | Apache-2.0 | 8,677 | 2026-11-12 | Rust |  |
| craft | storytold/artcraft | Apache-2.0 | 40,779 | 2026-11-12 | Rust |  |
| graphics | linebender/vello | Apache-2.0 | 4,490 | 2026-11-12 | Rust |  |
| graphics | linebender/resvg | Apache-2.0 | 4,185 | 2026-11-11 | Rust |  |
| graphics | gfx-rs/wgpu | Apache-2.0 | 18,524 | 2026-11-11 | Rust |  |
| graphics | LottieFiles/dotlottie-rs | MIT | 289 | 2026-11-12 | Rust |  |
| graphics | pop-os/cosmic-text | Apache-2.0 | 2,189 | 2026-10-27 | Rust |  |
| ui | DioxusLabs/dioxus | Apache-2.0 | 39,732 | 2026-11-11 | Rust |  |
| ui | tauri-apps/tauri | Apache-2.0 | 112,832 | 2026-11-12 | Rust |  |
| ui | slint-ui/slint | NOASSERTION | 24,571 | 2026-11-12 | Rust |  |
| ui | emilk/egui | Apache-2.0 | 32,245 | 2026-11-12 | Rust |  |
| ui | iced-rs/iced | MIT | 32,014 | 2026-11-12 | Rust |  |
| ui | AccessKit/accesskit | BSD-3-Clause | 1,559 | 2026-11-09 | Rust |  |
| speech+audio | ggml-org/whisper.cpp | MIT | 55,131 | 2026-11-10 | C++ |  |
| speech+audio | tazz4843/whisper-rs | Unlicense | 942 | 2025-07-30 | Rust | archived |
| speech+audio | k2-fsa/sherpa-onnx | Apache-2.0 | 15,905 | 2026-11-12 | C++ |  |
| speech+audio | SYSTRAN/faster-whisper | MIT | 26,690 | 2026-11-12 | Python |  |
| speech+audio | snakers4/silero-vad | MIT | 10,644 | 2026-10-22 | Python |  |
| speech+audio | RustAudio/cpal | Apache-2.0 | 4,020 | 2026-11-11 | Rust |  |
| tts | OHF-Voice/piper1-gpl | GPL-3.0 | 6,261 | 2026-11-11 | C++ |  |
| tts | hexgrad/kokoro | Apache-2.0 | 10,075 | 2025-08-06 | JavaScript |  |
| tts | resemble-ai/chatterbox | MIT | 27,772 | 2026-11-04 | Python |  |
| tts | SWivid/F5-TTS | MIT | 15,569 | 2026-11-03 | Python |  |
| local ai | leejet/stable-diffusion.cpp | MIT | 7,995 | 2026-11-10 | C++ |  |
| local ai | huggingface/candle | Apache-2.0 | 21,308 | 2026-11-10 | Rust |  |
| local ai | ggml-org/llama.cpp | MIT | 134,306 | 2026-11-12 | C++ |  |
| local ai | EricLBuehler/mistral.rs | MIT | 7,832 | 2026-11-09 | Rust |  |
| local ai | ollama/ollama | MIT | 186,768 | 2026-11-12 | Go |  |
| local ai | ml-explore/mlx | MIT | 29,152 | 2026-11-11 | C++ |  |
| local ai | pykeio/ort | Apache-2.0 | 2,615 | 2026-11-11 | Rust |  |
| local ai | Wan-Video/Wan2.1 | Apache-2.0 | 17,424 | 2026-03-05 | Python |  |
| local ai | Lightricks/LTX-Video | Apache-2.0 | 11,372 | 2026-11-02 | Python |  |
| interop+agents | contentauth/c2pa-rs | NOASSERTION | 446 | 2026-11-12 | Rust |  |
| interop+agents | modelcontextprotocol/rust-sdk | NOASSERTION | 4,110 | 2026-11-11 | Rust |  |
| interop+agents | Breakthrough/PySceneDetect | BSD-3-Clause | 5,438 | 2026-11-10 | Python |  |
| supply chain | EmbarkStudios/cargo-deny | Apache-2.0 | 2,491 | 2026-11-12 | Rust |  |
| supply chain | mozilla/cargo-vet | Apache-2.0 | 1,010 | 2026-10-22 | Rust |  |
| supply chain | ossf/scorecard | Apache-2.0 | 5,830 | 2026-11-12 | Go |  |

Not retrieved: redotvideo/revideo, RazrFalcon/tiny-skia, CycloneDX/cyclonedx-rust-cargo, axodotdev/cargo-dist.

## Appendix B. Method and limits

- 62 repositories were queried once each with unauthenticated GitHub API calls on 2026-11-12; 58 returned data before the quota ran out or a repository had moved. Licence files for ambiguous cases and the FilmCraft, craft-libs, SoundCraft and ArtCraft documents were downloaded as raw files and read.
- The time-unit comparison was computed, not quoted.
- The ten code findings were tested with probe tests against `main` at `545b827`; the probes were deleted and nothing was committed from them.
- No competitor product, local model, or Craft binary was run. No quality claim here is a benchmark.
- Source counts: this document rests on 58 repository records and about 12 documents read at source. The review's register lists 46 sources, mostly leads rather than full reads; the earlier feature map reports about 26 pages read in full. The original 500 to 2,000 source target is not met, and this document does not claim it is.
