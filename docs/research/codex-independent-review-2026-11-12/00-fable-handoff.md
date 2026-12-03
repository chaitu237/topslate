# Fable handoff: independent review, research and next decisions

**Prepared:** 2026-11-12  
**For:** project owner and Claude Fable 5.2  
**Purpose:** one entry point for reviewing the original project, research claims, Rust implementation direction, Craft suite, Drive storage and the next engineering decisions.

## Read this first

This file consolidates the review and points to the source documents. It does not replace the owner's original prompts, Fable's design, decision log, phase plans or in-progress code. The product name remains intentionally undecided.

The current direction from the owner is:

- Build a serious, extensible Rust media-creation studio and engine for people and developers, with research, scripting, image/video/audio generation and editing, direction, automation and a path to long-term professional capability.
- Consider open source and have no current product/provider spend. This supersedes assumptions that a paid AI key, licensing server, trial or commercial launch is required for the present milestone. No open-source licence is selected and nothing is authorized for publication by this direction alone.
- Make the new Craft releases and this independent source review part of Fable's product research and recommendations.
- Avoid repeating the original high-cost research failure: 26 concurrent agents consumed the session's five-hour limit. This handoff used bounded, focused research and one local shallow checkout per official repository; it did not fan out research agents or make paid API calls.

## Executive assessment

The strongest product direction is a local-first, offline-usable Rust engine with a first-class typed command API shared by the UI, CLI and agent interface. Build a narrow but complete creator journey first, while keeping the longer professional-studio ambition visible. Do not promise parity with Premiere, Canva, CapCut or OpusClip by listing features; prove the same fixture against real media, quality, memory, accessibility, reliability and recoverability.

The Craft suite contributes practical design patterns, not a ready-made product to copy wholesale. Highest-value findings from release-tagged source are:

- **Video memory:** FilmCraft has byte-budgeted frame LRU caches, frame-buffer recycling, random-access media readers and a cap of 128 simultaneously open handles. Its code explains that allocator-retained memory had reached about 2.5 GB after buffers were freed in a prior workload. Cache limits are per cache, so local limits do not equal a process-wide memory cap.
- **Real-time audio:** SoundCraft keeps allocation and blocking I/O out of the audio callback, using preallocated buffers and lock-free handoff to workers.
- **Render correctness:** multiple editors keep a CPU rendering path as reference and compare accelerated paths against it.
- **Automation:** a typed command registry, inspect/describe methods, batch scripts and structured errors make GUI actions reusable by CLI and agents.
- **Security:** explicit read/write roots, safe mode, plugin grants and hostile-file budgets are valuable; roots that follow symlinks still need canonical checks and OS-level confinement.
- **Release/process:** verify exact release bytes, app/CLI pairing and signing; retain third-party notices. A release's top-level licence does not cover every bundled font, codec, plugin, model or trademark.

These are code/document findings, not performance claims independently measured on this Mac. The new GUI apps were not launched and no end-to-end workflow or benchmark was run.

## Current work state and preservation boundary

At this handoff check, the studio checkout is on branch `phase-1-headless`, HEAD `c5e978291f4f9d177ee7b0255d33c02a94f09a9f`, with modified and untracked files. The dirty state includes changes in `studio-data`, `studio-providers`, `studio-spec`, tests, prompt files and the provider schema. Earlier review notes were written against an older HEAD (`a737377`) and may describe implementation gaps that have since changed. **Before relying on any earlier code finding, inspect the current diff and reproduce it against this HEAD. Do not discard or overwrite the owner's/Fable's uncommitted changes.** No tests were run as part of this handoff.

The installed Craft versions are listed in `/Users/chaitanyadawkhar/artcraft test/runtime/installed.json` and `runtime/desktop-apps.json`. The 13 old app bundles and CLI binaries were replaced with current releases; projects, configs, examples and evidence were retained. The latest release archives remain in Drive. One Drive connector download of the DeckCraft CLI was truncated despite the listed size, so re-download and hash any Drive archive before use; the installed copy came from the matching GitHub release and passed the release digest check.

## What is complete, partial and not established

### Completed in this review

- Audited the original Fable transcript and project context to the extent recorded in `01-handoff.md`.
- Reviewed prior market/source summaries and produced a source register, research queue and feature map.
- Inspected 13 Craft release-tag repositories at installed versions. Exact tags and commits are in `12-source-code-review-and-studio-optimization.md`.
- Captured all 13 installed CLI help interfaces in `/Users/chaitanyadawkhar/artcraft test/runtime/evidence/release-help-2026-11-12/`.
- Replaced all 13 app bundles and CLIs, with release SHA-256 verification before install, CLI signature checks and app Gatekeeper acceptance.
- Reviewed Google Drive as storage and the supplied external-drive/macOS-permissions sources; no broad security permission change was made.
- Wrote explicit, evidence-labelled recommendations for open-source/no-current-cost direction, memory, performance, security, accessibility, product scope and staged experiments.
- Audited the original paid-product decisions against the newer no-current-cost/open-source direction, corrected overbroad FFmpeg claims, and added a release/licensing research queue in [13-open-source-cost-and-ffmpeg-decision-audit.md](13-open-source-cost-and-ffmpeg-decision-audit.md).

### Still partial

- The requested 500–2,000 source sweep is not complete. Fable's original saved feature map reported about 26 pages read in full. Recovered historical agent logs have 186 fetch-attempt entries, which are not 186 verified reads. Later independent research is a targeted sample, not representative market research.
- Some supplied pages could not be opened and the storage-related YouTube links could not be watched/transcribed. Each status is in `08-external-storage-source-review.md`.
- Craft research is release-source/CLI-interface inspection, not exhaustive line-by-line review of all 13 large codebases. Full-dependency/legal audit, runtime security testing, GPU/memory benchmarking and real-user quality assessment remain undone.
- No integration proof has established whether to embed a Craft library, run a sandboxed child process, interoperate through project interchange or build a feature natively.
- The open-source licence, contribution model, project governance, support/funding model, provider defaults and product-name/trademark clearance remain owner decisions.
- D-003 and D-060–D-065 are historical paid-product decisions. The newer owner direction supersedes their commercial-only implementation for current scope; see the addendum for the exact mapping. Do not treat the old “ready to sell” phase as current acceptance criteria.

### Not proven by this review

- The Google Drive File Provider folder is not an external SSD. It is cloud-backed, cache-managed storage. It is suitable for archives/backups/handoff; treat active database, Git worktree, build and render scratch as local-storage workloads unless conflict/recovery tests prove otherwise.
- Release signature/hash acceptance is not a full binary audit. `codesign --verify --deep --strict` reported FinderInfo extended-attribute warnings on app bundles, while macOS Gatekeeper accepted the bundles as notarized Developer ID apps. Record both facts; do not claim strict bundle verification succeeded.
- CLI `--help` and source docs do not prove features work correctly or render quality is publishable.
- A successful technical render is not creator approval, rights clearance or a monetization guarantee.

## Recommended development order

### P0: complete one trustworthy creator path

1. Reconcile Fable's current diff and current tests on the current HEAD.
2. Make an offline project with user-owned media, exact timeline time, edit/undo/reopen, captions and voice/music mix.
3. Import real video/audio; produce full-length MP4 in landscape and vertical; decode and inspect the saved output.
4. Make writes atomic and recovery safe; handle missing media, partial renders, cancellation and restart.
5. Add memory/CPU/storage accounting before adding more concurrent generation/render jobs.

### P1: controls and trust

- Fix/retest current risks from the older handoff against this HEAD: spec conflict and data loss, stale generated assets after upstream edits, atomic spend reservations and uncertain provider charges, export true-peak/final-file checks, cache identity/provider/version, blocked helper deadlines, SQLite/WAL migration safety, per-acquisition rights provenance and real VoiceOver/keyboard accessibility.
- Keep no-key/offline operation fully usable. Local AI can be an optional capability after model licence, disk, M4 16 GB peak memory, latency and English/Marathi quality are measured. Paid calls stay disabled unless deliberately configured and approved.
- Agent tools start read-only, expose typed proposed diffs, and separately gate writes, spending, plugin installs, uploads and publication.

### P2: integrate where evidence beats rebuilding

Run a matched fixture against the Rust implementation and candidate Craft engines. First candidates: FilmCraft for editing/render interchange, SoundCraft for long-session audio, EffectCraft for titles/motion, and PhotoCraft/VectorCraft for stills/brand assets. Measure integration effort, edit semantics, failure behavior, memory, output quality and licensing. Do not copy code or bundle binaries until the relevant licence, dependency and codec questions have been reviewed.

### P3: expand the studio

Only after P0/P1 work: transcript editing and long-to-short repurposing; visual-aware clip selection with reviewable evidence; brand kit/recipes; model/provider adapters; accessibility-reviewed multitrack editing; optional agent automation; publishing. Keep the pro-editor destination and interchange support matrix explicit. Do not build shallow feature clones across all competitors at once.

## Research and artifact map

| File | Use it for |
|---|---|
| `01-handoff.md` | Original session audit, Fable decisions and risks discovered in the code snapshot reviewed earlier. Revalidate code-specific claims against current HEAD. |
| `02-source-register.md` | Source quality, URLs, what was actually read, and confidence boundaries. |
| `03-feature-and-execution-map.md` | Competitor features, product tiers and recommended order. |
| `04-recovered-research-queue.md` | What the abandoned research attempted and the remaining research backlog. |
| `05-craft-family-research.md` | Installed-vs-latest Craft inventory, pinned source notes, licensing/security and integration candidates. |
| `06-user-workflows-and-offline-ai.md` | Practitioner workflow observations, local/offline option caveats and evaluation design. |
| `07-agent-video-workflows.md` | Claude/agent video workflows and transferable patterns. |
| `08-external-storage-source-review.md` | User-supplied external disk, Docker, Xcode and permission links, including access failures. |
| `09-craft-reverse-engineering-status.md` | What archive/binary inspection means and what is or is not complete. |
| `10-google-drive-as-storage.md` | Current Google Drive File Provider mode, practical storage layout and permissions distinction. |
| `11-craft-release-interface-reverse-engineering.md` | All 13 release CLI capabilities and first-pass engineering lessons. |
| `12-source-code-review-and-studio-optimization.md` | Release-tag source findings, memory/performance/security/accessibility recommendations and next experiments. |
| `13-open-source-cost-and-ffmpeg-decision-audit.md` | Paid-decision supersession, no-cost workflow definition, FFmpeg corrections, release model and licensing research backlog. |
| `docs/superpowers/specs/2026-11-11-opuscraft-rust-engine-design.md` | Fable's approved design; product name is still placeholder. |
| `docs/superpowers/plans/2026-11-12-phase-0-foundations.md` | Phase 0 plan and decisions. |
| `docs/superpowers/plans/2026-11-12-phase-1-headless.md` | Phase 1 plan; reconcile with current code and owner changes. |
| `docs/decisions/decision-log.md` | Prior decisions and rationale; new owner direction supersedes paid-only assumptions. |
| `docs/research/00-feature-map.md` | Fable's original competitive feature map, before the independent review. |

## Copy/paste request for Fable 5.2

> Review `docs/research/codex-independent-review-2026-11-12/00-fable-handoff.md` and every linked research/design/plan artifact before changing code. Compare the conclusions with my original prompts and current working tree. The product should be open-source-capable and have no current spending requirement; do not select a licence or publish anything without my decision. The product name is still undecided. Preserve all existing work and inspect current `git status`/diff first; older findings refer to an earlier HEAD and may be stale. Do not fan out large agent swarms or make paid API requests. For each major claim, say whether it is source-inspected, vendor/upstream-reported, independently measured, inferred or unknown. Correct factual errors and contradictions, especially in pricing, licensing, current provider availability, Craft capabilities and phase status. Reconcile the recommended memory, security, accessibility, offline, UX, no-cost and future-proofing requirements with the approved design and current Rust implementation. Prioritize one no-cost/offline end-to-end creator workflow, then run a matched, rights-cleared fixture to compare native Rust work with FilmCraft/SoundCraft/EffectCraft integration. Return: (1) corrections to this handoff, (2) decisions that need my input, (3) revised phased plan with acceptance criteria, owners/dependencies and resource budgets, (4) a source/research gap list with verified source counts. Do not implement until I review the revised plan.
