# Craft source-code review and Rust studio optimization handoff

**Date:** 2026-11-12. **Scope:** source at the release tags currently installed, local static inspection, CLI help captured from the binaries, and project memory/decision context recorded in this research set. No application code was changed. This is a focused architecture, memory, performance, security and product review; it is not a line-by-line audit, runtime benchmark, security certification or legal opinion.

## Source basis and confidence

Thirteen repositories were shallow-cloned at their exact release tags into `/tmp/craft-source-review-2026-11-12/` for inspection. The installed desktop and CLI binaries were replaced earlier in the turn with the matching GitHub release artifacts. All 26 release archive SHA-256 hashes matched the official GitHub release metadata before installation; CLI signatures passed strict verification and app Gatekeeper checks accepted notarized Developer ID. GitHub's project architecture/performance docs and selected source modules were reviewed. All 13 CLI `--help` outputs are recorded in `runtime/evidence/release-help-2026-11-12/` in the ArtCraft workspace.

Evidence labels used below:

- **Source inspected:** visible in a release-tagged code/doc path; strongest evidence for implementation design, but not independent proof of performance or correctness.
- **Upstream reported:** repository documentation/benchmark/test count; useful lead, not independently reproduced here.
- **Recommendation:** application to our studio, derived from inspected designs and our own project constraints.
- **Unverified:** needs a real benchmark, workflow or qualified review.

Pinned release source checkouts and HEAD commits:

| Repository | Tag | Commit |
|---|---:|---|
| filmcraft | v0.20.1 | `cedf0c9bd060eb06a977d532402be2097c9ebe42` |
| soundcraft | v0.20.1 | `a52bbdccbe15342f44e0de1906bf71a621e7a68f` |
| effectcraft | v0.24.1 | `582344dd4ef462362c02e56e3094de7af01847ab` |
| photocraft | v0.23.1 | `45066c48292e92229ada3459a83453439514c83d` |
| vectorcraft | v0.24.1 | `f4922aa7ac99a4f6d56fc68a83a44945207ec610` |
| lightcraft | v0.21.1 | `361e3bc0c838ffe5e5cea515b1fe5b71951989c6` |
| designcraft | v0.20.1 | `33a467872268c98536231491865b4011b0275b17` |
| figcraft | v0.18.1 | `4acc293c2ec941ac1400837ee7e3ab51780399f8` |
| pdfcraft | v0.21.1 | `b503b2e62dfeec5598f344e4e287d9c9cbdb34fa` |
| wordcraft | v0.18.1 | `079f478bd85df7bcc567e3bafa7d7219096f9c3c` |
| deckcraft | v0.18.1 | `7cc73ab1895ed2e30c8afbcada20c70b9ea0a440` |
| gridcraft | v0.19.1 | `476448d7d9f3a5f8e93fcf7d98b47fd52293fe7f` |
| cadcraft | v0.20.1 | `7526dc62c14e71b3c8d46e73bbf1fa29ef506af1` |

## What the source shows about the engines

### FilmCraft: strongest video core and memory-management reference

**Source inspected:** the engine is a layered Cargo workspace. The edit engine is headless and feeds the desktop UI, CLI, control channel and MCP. Project-changing actions use a command registry with IDs, typed parameters, enabled predicates and structured results. Time is integer ticks with rational frame rates; the project is an `Arc<Project>` and undo uses copy-on-write snapshots so readers can render/export a stable snapshot without locking the active edit. The CPU compositor is the reference implementation and the GPU is a fast path tested against it. See [`docs/architecture.md`](https://github.com/storytold/filmcraft/blob/v0.20.1/docs/architecture.md), `crates/frame/src/pool.rs`, `crates/media/src/cache.rs`, `crates/media/src/reader.rs`, and `crates/gpu/src/fx_tests.rs`.

**Source inspected:** frame allocation is treated as a measured bottleneck. `frame/src/pool.rs` describes allocator retention after decode workloads and reuses plane buffers and compositor float buffers. It keeps bounded idle shelves (192 MiB per sample plane type; 320 MiB for float images), only recycles unshared `Arc` buffers, requires callers to overwrite reused float buffers, and exposes reuse/idle-byte counters. Standalone export trims the float pool and media pools at work boundaries. These are explicit upper bounds for idle reusable buffers, not a global process-memory ceiling.

**Source inspected:** `media/src/cache.rs` implements a byte-budgeted frame LRU with hit/miss statistics and evicts toward 90% of its per-cache budget. Individual generated/still/sequence sources use 256 MiB caches; budgets are local to each cache, so the sum can exceed one 256 MiB limit. `media/src/reader.rs` reads media by byte range instead of loading indexed container files wholesale and caps simultaneously open media handles at 128 through an LRU pool. Standalone formats can still be read whole; the reader refuses non-regular/unbounded sources and caps how much it reads. Decoders such as DNx enforce dimension-derived allocation limits.

**Source inspected:** parallel work is applied to per-row/pixel operations (`rayon`) and bounded decimation generates lower-resolution frames for previews; test modules compare GPU results to CPU and include hostile-parameter bounds. **Recommendation:** copy the pattern of one simple, deterministic CPU oracle plus optional GPU acceleration, with image-difference tolerances and a full CPU fallback. A GPU API existing does not prove speedup on every device.

**Unverified:** reported benchmark numbers in upstream docs have not been reproduced on this M4, and the global memory behavior under concurrent playback, thumbnails, waveform generation, export, and user interaction is not established. A collection of bounded caches can still create a large aggregate working set.

### SoundCraft: real-time audio isolation

**Source inspected:** playback capture preallocates scratch buffers and communicates through a bounded lock-free ring; a writer thread performs file I/O outside the device callback (`crates/playback/src/record.rs`). Realtime thread checks prevent blocking or waiting on Rayon from the audio callback (`crates/mix/src/threads.rs`). Unsafe code is confined to plugin host FFI modules per `docs/architecture.md`; the application/session/command layers remain independent from the UI. Audio and offline bounce share the mix engine.

**Recommendation:** our audio callback must never allocate, perform filesystem/network work, take a blocking mutex, wait for a worker pool, or call an AI provider. Use preallocated buffers, bounded lock-free queues, a dedicated writer/worker, clear underrun/overflow behavior, latency reporting, and tests proving output is independent of block partitioning. This pattern is useful even if initial audio mixing is simpler than a full DAW.

**Unverified:** source code and plugin API descriptions do not prove glitch-free playback under plugin overload or large sessions; measure callback deadline misses, underruns, peak memory, PDC and bounce parity with real plugins/devices.

### EffectCraft: motion, timelines and deterministic compositions

**Source inspected:** one typed composition/property tree feeds GUI, CLI, JSON scripting and MCP. Tick-based time and rational rate handling support keyframes, Bezier easing, transforms, blend modes, compositing, masks and rendering. The release source has CPU-parallel raster paths and native format/codec modules. The CLI exposes property introspection and frame/range exports, quality/resolution/channel controls. The architecture lists a `MaskModel`/`FaceModel` boundary and model licence/size/hash metadata, making ML a replaceable capability. See `docs/architecture.md` and `crates/raster`, `crates/keyframe`, `crates/segment`.

**Recommendation:** represent titles/captions/motion graphics as editable, time-based scene objects with a stable render contract. Keep model adapters, model licences, weight hashes and hardware requirements separate from the composition format. Ensure preview and export use identical timeline semantics.

**Unverified:** encoder output quality, codec patent exposure, parity on real GPU and quality/latency of segmentation models require separate tests and legal review.

### PhotoCraft and VectorCraft: image fidelity and extension boundaries

**Source inspected:** PhotoCraft separates document, engine commands, codecs, algorithms, render and UI. Its architecture documents a CPU compositor as reference and GPU path for display, shared immutable payloads (`Arc`) and many targeted performance investigations. Native project saves are atomic. Its security/fuzz fixtures and import/export parity suites are more informative than claimed format counts. Large raster work can still require massive temporary memory; inspect per-operation limits and tile behavior before adopting filters.

**Source inspected:** VectorCraft separates document data and operations from the UI, has headless CLI/MCP and a plugin runtime based on WebAssembly (`wasmi`), and provides Safe Mode, plugin grant records, optional plugin approval and agent read/write roots. Its help explicitly warns that symlinks are followed. A lexical root check by itself therefore cannot guarantee filesystem confinement; canonical path checks plus OS sandboxing are needed for adversarial files/plugins.

**Recommendation:** preserve media source pixels and non-destructive edits; use tiled/region processing and explicit peak-memory budgets for still images. For plugins and agents, capability grants must be explicit, session-scoped where possible, auditable and revocable. Never equate WASM or a configured project root with complete isolation.

### LightCraft: RAW photo pipeline and high-memory algorithms

**Source inspected:** layered RAW/library/document pipeline with a command registry and scripting interface. The repo includes a dedicated guided-filter memory note and per-stage development controls; its CLI help is broad and contains model/cache installation or update operations. Treat such operations as external network, disk and licensing effects.

**Recommendation:** a future colour pipeline should separate decode, demosaic, working colour space, grade graph and export. Each stage needs dimensions/bit-depth-aware temporary budgets; user-facing memory and proxy settings should say what quality changes they make.

**Unverified:** actual RAW support, GPU/CPU latency, peak RAM and colorimetric accuracy are not tested here.

### DesignCraft, FigCraft and DeckCraft: layouts and visual interchange

**Source inspected:** these are engine-first command/document systems with editable native documents, headless render and conversion paths. DesignCraft adds page-level export and PDF/X validation; FigCraft documents best-effort import for some external design formats; DeckCraft separates PPTX parsing, show/timing state, slide render and export, and caps copied/decoded package payloads. The same command/session patterns make an unattended but inspectable batch workflow possible.

**Recommendation:** build creator deliverables from a persistent asset graph with editable sources and export copies. Importers must preserve source/target differences in warnings; do not silently claim round-trip equivalence. Use per-archive entry, decompressed-byte, image-dimension and recursion limits for ZIP/XML office documents.

### PdfCraft and WordCraft: source intake and publishing checks

**Source inspected:** PdfCraft has explicit decode, metadata, comparison and recursion budgets in preflight operations, CLI `--root` controls, and a faux-redaction audit. WordCraft's `--strict` render/convert mode refuses output if glyphs or pictures cannot be faithfully drawn/decoded. These are examples of turning fidelity and input complexity into explicit outcomes.

**Recommendation:** represent source citations, rights and extracted text as separate assets with provenance. Hostile PDF/Office parsing belongs in a worker with memory/time/page limits. Redaction, OCR and translation need human-verifiable output and clear warnings; a heuristic audit is not a legal guarantee.

### GridCraft and CADCraft: data models and large-scene interaction

**Source inspected:** GridCraft uses a copy-on-write workbook model and formula dependency graph with recalc; CADCraft's entity store, spatial index, display-list rendering and geometry/constraint crates are separate from UI. The CLI exposes performance commands and roundtrip operations. Such structure supports fast partial updates without rebuilding the whole document.

**Recommendation:** our timeline/model should index clips and keyframes for visible-range queries, update only affected spans, and virtualize long tracks. Keep model mutation through validated commands; expensive previews can run from immutable snapshots and report the document revision they represent.

## Where the source suites optimize—and the costs

1. **Layer boundaries:** engines don't depend on UI; apps are adapters over commands. Cost: discipline and more explicit APIs. Benefit: headless automation, WASM possibilities and testable logic.
2. **Structural sharing:** `Arc` snapshots and copy-on-write data reduce cloning and blocking during undo, previews, and exports. Cost: sharing complicates reclamation and can prolong memory lifetimes.
3. **Bounded caches and reuse pools:** reuse prevents allocator churn, byte budgets limit stale cache growth, frame pools trim at task boundaries. Cost: accounting is approximate and local budgets add up; a global coordinator is still needed.
4. **Random access and open-handle pools:** decode just the sample/frame needed, cap file descriptors. Cost: more robust seek/index logic and storage latency dependence.
5. **Resolution/quality controls:** decimated frames, draft preview, scaled export and proxy-like paths. Cost: preview approximation must be visible and final output deterministic.
6. **Parallel CPU + accelerated path:** row/pixel parallelism and GPU implementations accelerate embarrassingly parallel work. Cost: thread oversubscription, upload/readback overhead, memory duplication, device variance; keep CPU fallback and benchmark on representative workloads.
7. **Realtime separation:** audio callbacks hand data off through bounded preallocated queues; slower writes occur elsewhere. Cost: explicit backpressure/dropout handling and worker lifecycle.
8. **Resource caps in importers:** cap recursion, decompressed bytes, objects, samples, dimensions, paths and processing depth. Cost: some valid edge-case files are refused; limits should be explained and configurable within safe ceilings.
9. **Typed automation surfaces:** commands and schemas reduce UI fragility and let AI propose reviewable edits. Cost: schema evolution and compatibility/versioning work.
10. **Fidelity checks:** CPU/GPU image comparison, format roundtrips, strict exports and warning reports. Cost: reference fixtures need ownership, licences and ongoing maintenance.

## Recommendations for our engine/studio, from high to low level

### Product and architecture

- Keep the project name and service/model catalogue configurable. Do not build mandatory licensing, subscription, provider spend or commercial-sale assumptions into the core: current user direction permits open source and no present cost. A future hosted service can be optional. Audit all-code/dependency/model/font/codec licensing before selecting a public licence or promising zero-cost use.
- Make one project/document model, one command API and one render/job graph power the UI, CLI, MCP and possible local agent interfaces. UI actions should dispatch the same typed commands as automation.
- Store media and generated artifacts in a content-addressed library but keep source asset identity, source hashes, provider/model/version/prompt/rights and edits as separate provenance records. Identical bytes can have different origins and rights contexts.
- Preserve authoring files as the source of truth; MP4 is a delivery. Include portable project/media relinking, graceful missing-media recovery, schema migrations, autosave and snapshots.
- Adopt interoperability deliberately: FCPXML, EDL/OTIO and subtitle/image/audio formats where tested; build a small number of high-quality local edit features before claiming Premiere parity.

### Memory, CPU, GPU and storage

- Define a **global resource budget** from available RAM, GPU memory and project settings. Allocate sub-budgets to decoded frames, preview cache, thumbnails, audio, waveform, generated assets and render workers. Track live + idle/reusable bytes separately; trim idle pools after long exports or user request.
- Use bounded LRU caches keyed by full identity: media hash + stream + frame/sample + transform + color space + decode quality. Provider job caches must include provider, account/tenant where relevant, exact model revision, request schema and options. Validate cache files before reusing.
- Use byte-range readers, background metadata probing, bounded open-file handles, proxies/thumbnail tiers and seek indexes. Reject non-regular files, unbounded streams, suspicious dimensions/durations, decompression bombs and recursion. Bound every decoded sample, not just archive size.
- Build a deterministic CPU renderer first as the reference; add GPU fast paths only where measured. Compare output within explicit tolerances, benchmark end-to-end with upload/download costs, and gracefully fall back when unsupported.
- Separate interactive work from export work. Prioritize visible playback and UI responsiveness, reduce preview resolution under load, cap worker concurrency, expose queue depth and cancel cooperatively at frame/chunk boundaries.
- Audio callbacks use preallocated fixed blocks and bounded lock-free queues; mix/export and disk/network work run on worker threads. Report device latency, xruns and discontinuities; keep offline bounce behavior reproducible.
- Design storage tiers: local project DB/index and cache on a reliable local APFS volume; cloud Drive for archive/backup/handoff, with explicit download/offline/sync state. Do not place SQLite, live render scratch or a Git working tree in a cloud placeholder folder without conflict/recovery testing.

### Safety, privacy and trust

- Every imported file is untrusted. Use decoder workers with memory/time/size limits, no implicit URL protocols, canonical-path checks, symlink policy, safe archive extraction and atomic writes. Failure must preserve the original project.
- Give agents read-only project context by default; require typed diffs and user review for edits. Independently gate AI spending, file writes outside project, plugin install, credential use, upload and publication. Keep API keys in OS secret storage and redact logs.
- MCP/CLI roots should be enforced at the filesystem boundary, not only in UI or prompt text. Symlink resolution, race-safe opens, sandboxing and explicit network policy are necessary.
- Show provenance and warnings alongside assets; let creators correct scripts/transcripts/captions; never present unverified model-generated facts as research citations.
- Do not label C2PA, licence, AI disclosure, redaction, loudness or policy checks as passed unless the required signed/decoded/validated evidence exists.

### Accessibility and usability

- Accessibility is a core constraint: keyboard navigation, visible focus, screen-reader names/status updates, text scaling, contrast, reduced motion, non-color status cues and recovery instructions. Test the real timeline UI with VoiceOver; engine-first architecture alone does not provide accessibility.
- Make onboarding task-based: import/create project → source/research → script/storyboard → choose/approve assets → edit/preview → quality review → export. Keep a usable offline path with zero provider configuration.
- Keep draft and final states explicit. Show which scene/media is stale after upstream edits, estimated storage/spend/time before a job, and recoverable errors with the next useful action.
- Expose common edits through direct manipulation and matching keyboard/CLI commands. Long projects need virtualized timelines, visible proxies/waveforms, markers, selection range and non-destructive trims.

### Engineering process and release discipline

- Pin every source and binary to release tag, commit, archive digest, signature identity, toolchain and SBOM. Check bundled fonts, codecs, model weights, examples and trademarks separately from the top-level software licence.
- Enforce crate layering, dependency allow/deny policy, formatting/lint/build checks, fuzzing at parser boundaries, deterministic fixtures, migration/backup tests, and offline builds. Keep all-source and binary claims distinguished.
- Maintain a small golden media set with legal/consented assets: VFR, 23.976/29.97, long GOP, HDR/SDR, alpha, corrupt/truncated, missing, huge metadata, multilingual captions, 48/44.1 kHz, clipping and long audio. Record expected decode, sync, frame hash/tolerance, loudness and peak.
- Performance acceptance must include cold and warm paths, 1080p/4K, landscape/vertical, 1/10-minute projects, peak RSS, GPU use, CPU time, UI frame latency, seek latency, export speed, disk footprint and A/V drift. Use user-configurable thresholds on hardware tiers; avoid a single machine's speed claim.
- Run crash/restart and power-loss tests around save/export/job state. Use transactional temp outputs and SQLite's backup/checkpoint APIs. A completed task means artifact decodes, metadata matches project settings, captions/audio align, and no partial temp is misreported as final.

## Highest-value next experiments

1. **FilmCraft comparison fixture:** on the new v0.20.1 release, import the same two licensed clips, edit at 23.976/29.97, split/trim, save/reopen/undo, render preview + MP4, compare A/V sync, color/alpha and peak RSS with our engine. Evaluate integration by adapter/interchange/child process, not code-copying before licence/security review.
2. **SoundCraft long-session proof:** 10-minute voice/music mix with 48 kHz, automation and mastering; measure callback drops, memory, bounce speed, loudness/true peak, output parity, plugin latency. Only use a disposable project and no external credentials.
3. **EffectCraft titles/captions proof:** 10-second multilingual title sequence in horizontal/vertical, alpha render, deterministic export and memory check; compare quality/precision with a small native Rust motion subsystem.
4. **Whole-suite load test:** open one heavy image/design/document, a long NLE timeline, audio session, thumbnails and export concurrently. The single-app cache caps cannot establish safe aggregate memory. Measure before integrating.
5. **Security boundary proof:** validate a tool cannot escape read/write roots via symlink, race, archive traversal, URL media or plugin install; test denial at both CLI/MCP and OS sandbox boundary.

## What remains unknown

No GUI has been launched since replacement, no workflow was run against the new binaries beyond read-only `--help`, and no benchmark was rerun. Source docs and code include project-authored tests and benchmark notes, but this review did not run the upstream test suites. Codec patent questions, model/service terms, trademark rules and each dependency's redistribution terms need qualified review. The archive truncation seen in one Google Drive connector fetch means cloud archive copies still need full re-download and hash verification before extraction; the matching official GitHub release was what we installed.
