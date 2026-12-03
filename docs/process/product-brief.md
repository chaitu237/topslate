# Product Brief

For contributors, designers, and reviewers deciding what Studio should and should not build.

## Problem

Creators abandon AI video projects mid-way when changing one sentence or visual forces regenerating or repaying for the whole project, and when model costs only become clear after calls run. In an Adobe/Harris Poll of 2,000+ US creators verified in `docs/superpowers/specs/2026-11-12-market-report-validation-and-strategy.md`, 47% quit mid-project, and 27% of those (about 13% overall) cited not being able to change one part without redoing the rest.

## Product in one sentence

Change one line of a script and get a new, checked video in under 30 seconds for about 5 cents, with the cost shown first, in English, Hindi, and Marathi (`docs/plan/MASTER-PLAN.md`).

Measured baseline on 2026-11-12 (`docs/phases/measurements-2026-11-12.md`): on a 12-scene project (`samples/batteries-80s.video.spec.md`), full generation took 3 min 37 s and $0.7808 (37 jobs); rewording one line took 33.2 s and $0.0584 (3 jobs made, 34 reused); `estimate` matched spent cost in all six direct runs.

## Who it is for

Three primary creators detailed in `docs/process/personas.md`:
- Weekly explainer and educational video creators
- Hindi and Marathi creators and educators (first non-Latin community)
- Developer-creators and coding-agent workflows using CLI/MCP tooling

## What it is not

Per `docs/plan/MASTER-PLAN.md` Part 1, the following remain out of scope:
- A general-purpose colour-grading NLE with hundreds of effects
- Talking-head / avatar generation
- Scraping consumer websites or bypassing anti-bot gates
- Watermark removal
- Publishing without standing user permission, platform AI-content disclosure labels, and originality checks
- A hosted SaaS service, cloud accounts, teams, or billing
- Training or bundling proprietary image/video models

## The five bets

From `docs/plan/ROADMAP-6-MONTHS.md` Section 1 (adopted 2026-11-12):
1. **Video build system:** Per-scene content-addressed jobs, exact invalidation (`G3`, `G4`, `G7`), segment caching (Phase B), and paced scheduling so changing one line rebuilds only what changed.
2. **Open spec format:** `video.spec.md` as source of truth, published as a versioned JSON Schema standard (`spec/`, Phase C8) where older projects continue to open cleanly.
3. **Open benchmark:** `bench/` measuring real wall time, edit-loop latency, cost certainty, peak memory, loudness compliance, and Indian-language caption accuracy against open tools on reproducible tasks.
4. **Indian languages:** Hindi and Marathi as first-class languages (calibrated reading time, script-as-truth captions, native-rated voices, local model path in Phase F), followed by eight more scripts (`A7`).
5. **Agent-native and safe:** One command registry backing the CLI, MCP (Phase C), chat assistant, and scheduled operator (Phases I–J), gated by one policy engine with explicit autonomy levels, spend caps, and file roots.
