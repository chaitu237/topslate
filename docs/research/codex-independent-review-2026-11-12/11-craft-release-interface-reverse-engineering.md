# Craft release interface and engine lessons

Checked 2026-11-12. Scope: 13 installed macOS app bundles and 13 matching official release CLIs. This is a versioned interface and packaging review, not a line-by-line reverse engineering of every source file or a security certification.

## Release replacement and evidence

The older 13 app bundles and 13 CLI executables under `/Users/chaitanyadawkhar/artcraft test/runtime/apps` and `runtime/bin` were replaced with these latest releases:

| Product | Version | Product | Version |
|---|---:|---|---:|
| FilmCraft | 0.20.1 | SoundCraft | 0.20.1 |
| EffectCraft | 0.24.1 | PhotoCraft | 0.23.1 |
| VectorCraft | 0.24.1 | LightCraft | 0.21.1 |
| DesignCraft | 0.20.1 | FigCraft | 0.18.1 |
| PdfCraft | 0.21.1 | WordCraft | 0.18.1 |
| DeckCraft | 0.18.1 | GridCraft | 0.19.1 |
| CADCraft | 0.20.1 | | |

All 26 official release downloads were independently fetched from the GitHub release URLs and matched the SHA-256 digest in the release API/manifest before replacement. Each CLI is a signed universal x86_64/arm64 binary; strict CLI signature verification passed. Each app passed `spctl --assess` as a notarized Developer ID app, and its Info.plist version matches the release. The mounted app bundles carried FinderInfo extended attributes, so `codesign --verify --deep --strict` reported a strict resource-metadata warning for that check; Gatekeeper nevertheless accepted the apps as notarized. Do not conflate that warning with a malware finding or a full bundle audit.

One Google Drive ZIP listing reported DeckCraft CLI as 94,288,920 bytes, but the Drive connector download returned 42 MB and failed SHA-256. That copy was not used. A fresh official GitHub download matched the recorded digest. This is evidence to verify downloads by full hash and size, not trust a cloud folder listing alone.

The installed version inventory is in `runtime/installed.json` and `runtime/desktop-apps.json`. A per-CLI `--help` capture is in `runtime/evidence/release-help-2026-11-12/`. The new releases are installed. User project folders, configurations, examples and historical evaluation evidence were retained. The new app GUIs were not launched; no media project was migrated or rendered with the new releases in this pass.

## What each released CLI exposes

- **FilmCraft — actual NLE engine:** headless and live-app bridge modes; JSON command execution and scripts; project/sequence inspection; media import/probe; frame rendering; queued export; presets and formats including H.264, HEVC, ProRes, DNxHR, APV, MXF, image sequences and audio; decode benchmark; offline-media reporting and explicit `--allow-offline` override. This is the strongest direct integration candidate. A managed service must use its project format, rational tick conversion, bounded media roots, offline handling and export queue rather than just driving UI clicks.
- **SoundCraft — DAW engine:** inspect/convert audio, create or edit sessions through commands/scripts, plugin inventory, parity report, MCP. This is suitable for narration/music mixing experiments; its actual memory-heavy decoding/recording architecture still needs long-file measurements.
- **EffectCraft — motion/composition engine:** inspect composition/layer properties, get/set animated properties and expressions, batch scripts/replay, frame or full render, RGB/RGBA channels, transparency, FPS, quality/resolution/codec/audio controls, MCP. Use declarative compositions and deterministic render settings for title/caption/motion templates.
- **PhotoCraft — raster editing:** convert among native project, PSD and raster formats; inspect layer trees/mode/depth; scripted edits; folder batch; droplets; persistent headless stdio or TCP session; MCP/headless/live bridge. Useful for thumbnails and still-frame treatment. Test PSD fidelity and batch atomicity.
- **VectorCraft — vector/brand editing:** native/headless/live bridge, commands and batch, Safe Mode, plugin system, permission grants/heavy budgets, MCP, separate read/write roots and explicit file roots. Excellent example of scoped tool permissions. Its docs say symlinks are followed, so roots alone may not be a complete OS sandbox.
- **LightCraft — RAW/photo library and development:** extensive commands/scripts for library import, selection, image development and batch export, plus a live-app bridge. Its help is substantially larger than many peers. Cache/model installation commands exist; they must be treated as network/storage operations and gated. Do not infer model downloads are offline or free.
- **PdfCraft — document research and delivery:** PDF metadata and text, page rendering, ordered edits, combine/extract/split, batch convert/OCR/optimize, schema listing, root option, and faux-redaction audit. Strong source-material intake, but documents are hostile input: sandbox parsing, cap resources, and never treat a faux-redaction check as a complete legal redaction guarantee.
- **WordCraft — script/research docs:** broad conversion (DOCX, legacy DOC read, PDF, ODT, RTF, HTML, Markdown, TeX, text, JSON, XML), info/text/structure inspection, render, strict mode that refuses output when glyphs or images fail, and markup output for comments/tracked changes. The `--strict` fail-closed export behavior is useful for final deliverables.
- **DeckCraft — slide-to-video inputs:** native and PPTX files, inspect slides/layout/theme, render slide and transition frames, convert, script commands, live app bridge, MCP, performance bench. A useful source for animated visual scenes; validate fonts, transitions, embedded media and timings after conversion.
- **GridCraft — spreadsheet/data workflows:** native sheet inspection and data tooling exposed through its headless CLI and MCP; release help supports scripted use. Use for chart and data-driven content, but validate formula recalculation and source provenance instead of trusting a rendered visual.
- **CADCraft — diagrams/vector engineering:** info, convert among DXF/DWG/DWT/SVG/PNG/PDF, scripted drawing commands, MCP, sample generator, synthetic large-entity performance test and DXF/DWG roundtrip command. Strong structured illustration route; don't use it in place of a video renderer.
- **DesignCraft — multi-page layout/print:** page-wise render/export, PDF options, in-process MCP with explicit read/write roots, PDF/X validation, benchmark/perf, document thumbnail, and batch scripts. Useful for brand kits, storyboards, one-sheets and print outputs; upstream calls it pre-alpha, so production parity remains unproven.
- **FigCraft — interface/prototype graphics:** `.figcraft`, Penpot 2.x and best-effort `.fig`/Sketch imports, SVG/raster conversion, page/layer export, headless scripts, MCP, perf, plugin publish and code-component mapping. Treat compatibility as best-effort and maintain roundtrip fixtures.

These are command-level capabilities from installed release binaries' help, supplemented by pinned-source docs already summarized in `05-craft-family-research.md`. Help is not proof that each feature works, is high quality, or is licensed for redistribution.

## Cross-cutting architecture and performance lessons

1. **One engine, several control planes.** Most products separate the same domain engine from a command-line interface, stdio MCP, and optional live-app bridge. Reuse an engine API and stable typed command registry; do not implement core edits only in UI handlers. Make headless behavior first-class for automation and reproducible rendering.
2. **Commands need schemas and observable effects.** `commands`, `describe`, `inspect`, JSON results, script files, per-step timing/errors and undoability metadata support capable agents and developers. Our app should expose versioned typed operations with preconditions, validation, undo policy, progress, cancellation and structured errors—not vague natural-language-only actions.
3. **Batch APIs reduce tool overhead.** JSONL/command scripts, persistent stdio sessions and batch folder actions avoid repeated process startup and model/tool round trips. Bound input sizes, step count and wall-clock time, stream progress, and make partial completion explicit.
4. **Preview/export should share rendering semantics.** Render-one-frame, range/scale/quality controls and named presets enable quick previews followed by deterministic final renders. Use preview proxies and cache by content hash + settings + engine version. Bound workers and memory; validate the decoded final file, not just the encoder exit code.
5. **Measure performance with tools that explain the bottleneck.** Several releases provide synthetic workloads or decode/open/draw/save/export benchmarks. Add representative 1-minute/10-minute/4K/vertical test fixtures and record peak RSS, cold/warm cache latency, seek time, dropped frames, export speed and A/V drift. Synthetic benchmarks cannot substitute for real-media profiling.
6. **Filesystem permissions need explicit design.** Read/write roots, safe mode, plugin grants, per-session approval and headless-vs-live bridge distinctions demonstrate that agent access should be a product feature. Resolve symlinks, canonicalize paths, reject traversal, cap file sizes, and enforce OS-level isolation for untrusted tools. A cwd or prompt instruction is not confinement.
7. **Fail closed on incomplete media/output.** FilmCraft marks offline media and exits nonzero; WordCraft strict export refuses degraded output; PdfCraft has a redaction-risk audit; CADCraft offers format roundtrip checks. Our pipeline needs explicit warning/blocking policy for missing media, stale generated assets, caption mismatch, loudness/true peak, corrupt outputs and provenance gaps.
8. **Native project files plus interchange.** Several engines retain editable project formats while exporting common media/document types. Preserve a stable native project and provenance graph; provide interchange/export to standard formats where feasible. Avoid making one lossy MP4 the only source of truth.
9. **Feature breadth belongs in adapters and a shared asset graph.** Craft apps span video, audio, motion, photo, vector, documents, slides, sheets, CAD and interface design. Integrate high-value specialist engines through provider adapters and project asset references; do not rebuild every editor in the first release. Keep optional tools replaceable as their formats, licences and APIs change.
10. **The app bundle and CLI are separate products.** CLI-only updates can omit application resources; app-only updates can leave a mismatched engine. Track paired app/CLI versions, checksums, architecture, signing identity, schema version and migration behavior as one release unit.

## Prioritized recommendations for the Rust studio

**P0 — finish the reliable core:** preserve exact rational timeline time; ingest and probe media in an isolated worker; make edits revisioned, undoable commands; share preview/export compositing; render real full-length MP4 with audio/captions; add cancel/retry/recoverable jobs; write output atomically; verify final media by decoding. Keep local project state durable and conflict-safe.

**P1 — make AI and agents trustworthy:** provider-neutral capability adapters; cost estimates and durable spend reservations; idempotency/reconciliation for uncertain generation outcomes; content-addressed asset cache keyed by provider/account/model/version/settings; clear stale-artifact invalidation; per-job provenance/rights; explicit human approval for paid calls, external uploads and publishing; root-confined agent tools with schemas and audit logs.

**P1 — creator workflow quality:** editable transcript and captions, source-to-script citations, storyboard and shot/asset mapping, focus point per aspect ratio, brand kit, reusable recipes, revisions, project history and render queue. Support original footage import, proxy generation, waveform and multiple tracks before promising pro-editor parity.

**P2 — integration breadth:** stable APIs and project interchange for FilmCraft-like editing, SoundCraft-like audio, EffectCraft-like motion and Photo/Vector/DesignCraft assets. Add specialist document/slide/data tools only where creator tasks demand them. Avoid bundling every desktop editor into the first customer workflow.

**P2 — distribution and sustainability:** carry third-party notices, font/codec/provider terms, binary signing/provenance, reproducible release metadata, updater rollback and user-controlled storage. If open source and no-cost are the current goals, remove assumptions that require a mandatory paid license server, trial or merchant-of-record before first use; optional hosted services can fund development later.

## Not done / evidence boundaries

- No new GUI was launched, no user project was opened or modified, and no real render/roundtrip/performance workflow was run against the new versions. The CLI help capture was a read-only interface probe; full functional testing remains separate.
- No source-code build or dependency-by-dependency audit was performed for these versions in this task; prior pinned-source observations are in `05-craft-family-research.md`.
- No network tracing, fuzzing, memory benchmark, malware scan, privacy audit, independent licence review or third-party asset inventory was done.
- The source release assets and archives on Drive remain available. The Drive connector truncation finding for DeckCraft means cloud copies should be fetched and rehashed before extraction; GitHub release downloads matched the documented hashes.
