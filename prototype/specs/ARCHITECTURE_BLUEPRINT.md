# OpusCraft Studio — Deep Systems Architecture & Implementation Blueprint

## Executive Scope & Research Synthesis

OpusCraft Studio is an autonomous-yet-steerable hybrid AI Video Editing & Content Creation Engine governed by a declarative RFC source of truth (`video.spec.md`), recipe-driven pipeline definitions (`app.json`), dynamic 7-dimensional model routing (`model-radar.json`), and a persistent resumable Rust DAG scheduler (`treadle`).

### Insights Adapted from Reference Case Study (`jy1Tvd76f70`)
Research into *"I Built Iman Gadzhi's $1,995 AI System for $34"* (Jordan Rafealov) highlights why creators are abandoning monolithic, high-markup AI wrappers in favor of transparent, modular, agent-driven studio recipes:
1. **Declarative Role-Specialized Studio Recipes (`app.json`)**: Rather than hardcoding a single video generator, workflows decompose into swappable recipes (*Deep-Tech Documentary*, *Higgsfield-Style Cinema Product Spot*, *Rapid Daily Science Short*) running for `$0.00` (offline local weights) to `~$0.39/run` (hybrid cloud burst).
2. **Cinema Camera & Motion Prompt Compilation**: Inspired by Higgsfield Studio + MCP camera workflows, every virtual lens in the 6-Camera Director Simulator compiles a deterministic **Cinema I2V Motion Packet** (focal length, dolly/push/roll trajectory, lighting contrast, and negative artifact guards) ready for LTX-2.5, Wan 2.2 CameraCtrl, Veo 3.1, or Kling 3.0.
3. **Companion Show-Notes & Study Guide Packaging**: Automatically compiles grounded `CREDITS` citations, chapter timecodes, and quantitative callouts from `video.spec.md` into a downloadable companion Markdown packet alongside video rendering.
4. **Explicit Scope Boundary**: Cold outreach/DM scraping bots from agency-hustle templates are intentionally excluded; OpusCraft focuses strictly on legitimate editorial research, non-linear filmmaking, accessibility compliance, and C2PA-authenticated multi-platform publishing.

---

## Six-Pillar Engineering Analysis (High-Level → Low-Level)

### 1. Accessibility & Inclusive Media Authoring (WCAG 2.2 AA + Media A11y)
- **Creator Motor & Keyboard Accessibility**:
  - Single-handed NLE transport bindings (`Space` / `K` Play-Pause, `J` `-1s` shuttle, `L` `+1s` shuttle, `S` Split at Playhead, `Cmd/Ctrl+Z` Undo, `Cmd/Ctrl+Shift+Z` Redo), guarded against firing inside text inputs.
  - Semantic ARIA (`role="tablist"`, `aria-selected`, `aria-pressed`, `role="status"`, paired icon+text state labels so color is never the sole indicator).
- **Vestibular & Cognitive Safety**:
  - `Reduced Motion` compositor mode (`prefers-reduced-motion` aware) disables continuous camera pan/zoom/Dutch-tilt motion during preview while preserving framing, safe-zone overlays, and word cues.
  - Cognitive Read-Time verifier (`>= chars / 23.5s`) flags rushed narration before rendering.
- **Viewer Output Accessibility**:
  - Frame-accurate **WebVTT (`.vtt`)** and **SubRip (`.srt`)** closed caption exports derived directly from integer `Flicks` cues.
  - **WCAG 1.2.5 Extended Audio Description (`.ad.vtt`)** track synthesized from scene visual blocking, camera framing, and quantitative data callouts.
  - Measured bottom luminance scrim guaranteeing `>= 4.5:1` contrast behind kinetic captions.

### 2. Ease of Use & Progressive Disclosure (UX & Design)
- **Three-Tier Complexity Curve**:
  - *Tier A (1-Click Creator)*: Choose an `app.json` recipe preset, type a topic + thesis, review scenes visually, and export.
  - *Tier B (Hands-On Editor/DP)*: Fine-tune cuts on the Flicks timeline, audition 6 focal lengths in the Director Monitor, and balance `-14 LUFS` sidechain ducking.
  - *Tier C (Systems & Agent Engineer)*: Edit `video.spec.md` directly, step the `treadle` DAG, clone `n8n` workflows with secret scrubbing, or drive edits from Claude Code / Cursor / Codex via MCP JSON-RPC.

### 3. Project Management & Production Governance
- **Staged Review Gates & FinOps Guardrails**: Four explicit checkpoints (*Research*, *6-Camera Direction*, *Rough-Cut Timeline*, *Publish*) prevent runaway GPU/API spend prior to human sign-off.
- **Persistent Resumable DAG (`treadle`)**: Models `Stage`, `Workflow`, and `StateStore` (`MemoryStateStore` + SQLite `rusqlite` DDL) with first-class `NeedsReview` suspension and `approve_review` resumption across process restarts.

### 4. Versioning, Branching & Provenance
- **Git-Style Named Timeline Snapshots**: Immutable point-in-time checkpoints (`ProjectSnapshot`) with structural diffs (`Δ clips`, `Δ duration`, `modified cameras`, `modified narration`) and 1-click non-destructive restore, complementing fine-grained `Undo`/`Redo` stacks.
- **Cryptographic Source-of-Truth Lock (`content_sha256`)**: `video.spec.md` hashes creative, schedule, render, and scene fields independently of the approval signature—so human sign-off resumes `Render` cleanly, whereas any creative edit invalidates stale downstream stages.
- **Optimistic Concurrency (`base_revision`)**: Prevents external MCP coding agents from overwriting concurrent human timeline edits.

### 5. Rendering & Memory Architecture
- **Zero-Drift Integer `Flicks` (`1s = 705,600,000 Flicks`)**: Exact integer divisibility across `24`, `25`, `30`, `48`, `50`, `60` fps and `44.1kHz` / `48kHz` audio sample rates eliminates floating-point subtitle/J-cut drift.
- **Stateless Frame Function (`frame = render(timeFlicks)`)**: Decouples `60fps` HTML5 `<canvas>` rendering from `~15Hz` throttled React UI updates (`0` GC stalls), while enforcing even pixel dimensions (`width & ~1`, `height & ~1`) for hardware YUV420p encoders.
- **Sequential `MemoryGovernor` (85% Ceiling)**: Time-slices model residency (`STT -> Evict -> Keyframe -> Evict -> DiT Video -> Evict -> Compositor Ring Buffer`) so peak VRAM equals `ringBuffer + max(single_stage)` rather than `sum(all_models)`, automatically bursting incompatible models to cloud APIs.

### 6. Low-Level Artifact Map
- `crates/opuscraft-scheduler/src/{lib.rs, spec.rs, dag.rs, store.rs}` — Rust `treadle` DAG state machine, `StateStore` persistence, and `video.spec.md` SHA-256 lock.
- `specs/opuscraft-foundational.yaml` — Master foundational studio YAML specification.
- `specs/schemas/app.schema.json` & `specs/examples/*.app.json` — Recipe-based studio app schema and validated presets.
- `specs/templates/video.spec.md` & `./video.spec.md` — Normative RFC-2119 project brief template and active source of truth.
- `specs/schemas/model-radar.schema.json` & `specs/model-radar.json` — Dynamic 7-dimensional model auto-discovery schema and telemetry registry.
