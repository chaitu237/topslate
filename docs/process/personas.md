# Personas and Jobs to Be Done

Derived from `docs/plan/DOCS-PLAN.md` (Section 5), `docs/superpowers/specs/2026-11-12-market-report-validation-and-strategy.md`, and `docs/plan/ROADMAP-6-MONTHS.md`. Direct user interviews have not yet been conducted (scheduled alongside Phase C/D).

## 1. Explainer and educational creator

- **Who:** Publishes researched 60–90 s or longer explainer videos weekly across landscape (16:9) and vertical (9:16) formats.
- **Core job:** Turn a researched script into narrated, captioned, loudness-compliant videos with predictable spend, then fix a single factual line or pacing tweak without regenerating the whole video.
- **Pain today:** Regenerating an entire video wastes time and budget; captions drift from the script; changing camera motion wastes image credits.
- **How Studio fits:** Cited research (`topslate research`), `estimate` before `--approve`, per-scene job reuse (`G3`, `G4`), free camera changes (`A2`/`G7`), and pre-render checks (`A5`).

## 2. Hindi and Marathi educator

- **Who:** Produces educational explainers in Hindi or Marathi (Devanagari script today; additional Indian scripts planned in `A7`).
- **Core job:** Get properly shaped Devanagari captions that match what the script actually says, accurate reading-time warnings, and intelligible voice pronunciation without paying for missing-glyph renders.
- **Pain today:** Tools miscount vowel marks/viramas as full characters, clip conjuncts/matras, show misheard ASR words on screen, or silently render empty boxes when a font lacks glyphs.
- **How Studio fits:** Grapheme-cluster reading time (`A3`), bundled `NotoSansDevanagari` with pre-render missing-glyph blocking (`A4`), script-as-truth edit-distance alignment (`topslate-core/src/align.rs`), and `--voice-check block` (`A6`). *Phase A listening check (`A8`, 2026-11-13):* both cloud voices (`hindi.mp4`, `marathi.mp4`) rated pronunciation `2/5`, tone `3/5`, `usable: no`, so local Indic voices (Phase F) moved ahead of Phase D.

## 3. Developer-creator / agent builder

- **Who:** Automates video production from repositories, CI/scripts, or AI assistants (`topslate` CLI, JSON output mode, upcoming MCP and `topslate-agent` in Phases C and I).
- **Core job:** Drive spec creation, estimation, generation, and rendering reproducibly with strict spend caps, machine-readable diagnostics, and safe hand-edits.
- **Pain today:** GUI tools cannot be scripted; AI wrappers leak keys in logs, ignore budgets, or silently clobber hand edits in source files.
- **How Studio fits:** Single binary + minimal helper, Keychain storage with pattern redaction (`topslate-secrets`), `--json` output, hard project/day micro-dollar caps (`topslate-jobs`), and hand-edit preservation (`video.spec.md`).
