# Documentation, licences, repository and presentation plan

Written 2026-11-12. Says which documents exist by release, who they are for, when each is written, and the standard each must meet. Agents write them as tasks in the phase named; the owner approves anything public.

## 1. Writing standard (applies to every document)

A document is rejected if it breaks any of these.

1. **Every factual claim is true today and checkable.** A number names how it was measured (machine, date) or links to its source. If it is not measured, it says "not measured".
2. **No filler.** No "powerful", "seamless", "revolutionary", "cutting-edge", "blazing fast", no emoji as decoration, no feature lists without what the feature does. Say what it does, for whom, and what it costs.
3. **Only real badges.** A badge appears only if a check produces it (build, licence, version). No vanity badges.
4. **Show, then tell.** Start with the command or the picture, then explain.
5. **Written for the reader named at the top.** A creator's page has no Rust; a developer's page has no marketing.
6. **Plain English** (and Hindi and Marathi where listed), short sentences, defined terms. Every command shown has been run; its output is pasted, not imagined.
7. **States its limits.** Each guide ends with "What this does not do".
8. **One source of truth.** Numbers come from `bench/` results; options come from the command registry; prices come from `data/`. Generate, do not retype.
9. **Reviewed against the product** before release: every command in the docs is run by `scripts/docs-check.sh` (task H11).

Structure follows the four kinds of documentation: **tutorials** (learn by doing), **how-to guides** (reach a goal), **reference** (look up), **explanation** (understand why).

## 2. The repository front door

| File | Content | Phase |
|---|---|---|
| `README.md` | One sentence on what it is; a 60-second demo (animated image or link); install in one line; first video in three commands; what it costs (measured table); what it does not do; links to docs, benchmark, spec; licence. Under 150 lines | H4 (draft at C exit) |
| `README.hi.md`, `README.mr.md` | The same, translated by a person or checked by a native reader | H7 |
| `CHANGELOG.md` | Keep a Changelog format; every release; written from the ledger | from A exit |
| `ROADMAP.md` | Public version of `ROADMAP-6-MONTHS.md` without internal notes | H4 |
| `LICENSE`, `NOTICE`, `THIRD_PARTY_NOTICES/` | Exists. Kept current by the reuse rule | ongoing |
| `CONTRIBUTING.md` | Exists (sign-off). Add: set-up, the task loop, how to add a provider, a voice, a style | G |
| `CODE_OF_CONDUCT.md` | Contributor Covenant, with a contact the owner chooses | H |
| `SECURITY.md` | How to report a vulnerability privately, supported versions, response time the owner can keep | H5 |
| `GOVERNANCE.md` | Who decides what today (the owner), how that changes as contributors arrive | H |
| `SUPPORT.md` | Where to ask questions; what is not supported | H |
| `CITATION.cff` | How to cite the software and the benchmark | H9 |
| `AGENTS.md` and copies | Exists | done |
| `.github/` | Issue forms (bug, feature, provider request), pull-request template with the task loop checklist, workflows (check, golden, release), funding file only if the owner wants one | H |

**Repository settings to apply at release** (owner does these; agents list them): branch protection on `main` with required checks; signed release tags; releases with checksums and a software bill of materials; private vulnerability reporting on; Discussions on; topics set; social preview image; no secrets in history (run a scanner before the first push).

## 3. User documentation (`docs/guide/`)

| Document | Kind | Reader | Phase |
|---|---|---|---|
| Install and first video | Tutorial | Creator | E |
| Your first Hindi or Marathi video | Tutorial | Creator | F |
| From your own footage to five clips | Tutorial | Creator | D |
| Working with the assistant | Tutorial | Creator | I |
| Letting the operator work for you, safely | Tutorial | Creator | J |
| How-to: change one scene; set a budget; use your own pictures; choose voices; export for each platform; hand off to an editor; use a local model; fix a flagged voice | How-to | Creator | as each feature lands |
| What things cost | Reference | Creator | C (generated from `data/` and `bench/`) |
| Command reference | Reference | Creator, agent | C (generated from the registry) |
| Spec file reference | Reference | Creator, agent | C8 |
| Troubleshooting | How-to | Creator | E |
| Privacy: what leaves your computer and when | Explanation | Creator | H |
| Responsible use: originality, AI labels, platform rules | Explanation | Creator | J |

## 4. Developer documentation (`docs/dev/`)

| Document | Content | Phase |
|---|---|---|
| `ARCHITECTURE.md` | The layers, the crates, how a run flows, the thin waist, with one diagram | C |
| Decision records `docs/adr/` | One page per decision: context, decision, consequences. Backfill the ten that matter (Rust, helper process, exact time, spec as truth, spend gate, Dioxus, Apache-2.0, sidecars, policy engine, segment cache) | C, then ongoing |
| Adding a provider | The recipe, the contract tests, the price file | C6 |
| Adding a local model sidecar | The protocol, the health check, the registry entry | F |
| Adding a command | Registry, effects declaration, tests | I2 |
| Plugin and style pack format | Manifest schema, examples | G |
| Testing guide | The loop, golden cases, reference images, fixtures, how to bless | A |
| Release guide | Checklist from tag to notarised build | H |
| API documentation | Generated by `cargo doc`, with crate-level overviews written by hand | H |

## 5. Product and engineering process documents (`docs/process/`)

These are the PDLC and SDLC records. Most already exist in some form; this gives each a home and a standard.

| Document | Content | Phase |
|---|---|---|
| Product brief | Problem, who it is for, what it is not, the five bets | A (from existing strategy docs) |
| Personas and jobs | Three creators (explainer, Indian-language educator, developer-creator), what each is trying to get done | A |
| Requirements with traceability | Each requirement → the task → the test → the golden case | maintained from the ledger |
| Definition of done | The loop in `MASTER-PLAN.md` 2.2 | done |
| Test strategy | Levels, what is automated, what a human checks, coverage of risks | A |
| Risk register | Risk, likelihood, impact, owner, guard; reviewed at each phase exit | A, then each exit |
| Threat model | Assets, trust boundaries, threats (keys, prompt injection, hostile media, agent misuse, supply chain), mitigations, tests | C, updated at I and J |
| Privacy statement and data map | What data, where it goes, how long | H |
| Accessibility conformance report | Checked against WCAG 2.2 level AA criteria that apply; what passes, what does not | E7 |
| Performance report | Benchmark results over time | B, each release |
| Release checklist and notes | Per release | H |
| Incident and postmortem template | What happened, impact, cause, fix, prevention; blameless | H |
| Phase exit reports | One per phase, already the practice | each phase |
| Decision log | The owner's existing log | ongoing |

## 6. The spec and the benchmark (public standards)

| Item | Content | Phase |
|---|---|---|
| `spec/README.md` | The format in plain words, versioning and compatibility promise | C8 |
| `spec/schema.json`, `spec/examples/` | Machine-checkable schema; five examples including Hindi and Marathi | C8 |
| `bench/README.md` | Tasks, metrics, rules for a fair run, how to submit a result | B6 |
| `bench/results/` | Data files; the tables in the README and docs are generated from these | B6, H9 |
| Technical report | Method and first results, 6 to 10 pages; a preprint if the owner wishes | H9 |

## 7. Licences: what must be updated and decided

| Item | Decision or action | When |
|---|---|---|
| Code | Apache-2.0 (done) | done |
| Documentation text | CC BY 4.0, stated in `REUSE.toml` and the docs footer | H |
| Spec text | CC BY 4.0; schema Apache-2.0 | C8 |
| Benchmark data and results | CC BY 4.0 | B6 |
| Sample videos, pictures, voices in the gallery | CC BY 4.0, only outputs we made; each with its spec, cost and the providers' terms checked for redistribution | H7 |
| Bundled fonts | SIL OFL 1.1, licence file beside each font (done for two; repeat for each added script) | A7 |
| Model weights | Never in the repository. `data/models/*.toml` records each model's licence, source, hash, size, and flags: gated, non-commercial, attribution required. The app shows the licence before a download and refuses silently-unknown licences | F8 |
| Third-party code we port | Notice file per source; Apache sources' NOTICE carried over | ongoing |
| Dependencies | `cargo deny` allow-list; publish a software bill of materials with each release | H5 |
| Contributions | Developer Certificate of Origin sign-off (done) | done |
| Name and logo | A short trademark policy: the code is free to use; the name and logo are not to be used to imply endorsement. Choose the name first | H |
| Copyright line | Owner to confirm the holder name in `NOTICE` | before H |
| Providers' terms | A table per provider: may outputs be used commercially, must AI content be labelled, data retention. Linked from "What things cost" | C4 |
| Codec patents | H.264 and AAC are patent-pooled; Apache-2.0 does not cover them. On the Mac we use the system's encoders. Before shipping other platforms, get legal advice and prefer AV1, VP9 and Opus by default | H6 |
| Privacy and content rules | Platform AI-label rules and synthetic-media laws change; the responsible-use guide carries a "last checked" date | J, H |

Not legal advice. H6 stays a lawyer's task.

## 8. The presentation

For sponsors, collaborators, grant bodies, employers and, if the owner's situation ever changes, investors. Built in H10 from real results only.

| # | Slide | Content | Source |
|---|---|---|---|
| 1 | What it is | One sentence and the 60-second demo | Demo |
| 2 | The problem | Creators abandon AI projects because one part cannot change without redoing the rest; costs are unpredictable | Adobe survey (verified), our measurements |
| 3 | What we do differently | Change one line: 26 s, 5 cents, cost shown first | `bench/` |
| 4 | Proof | Estimate equals bill; speed and memory against the best open editor on one machine | `bench/` |
| 5 | Who it is for | Three personas; Indian-language creators as the first community | Product brief |
| 6 | How it works | One diagram: spec → jobs → render, with the policy engine | Architecture |
| 7 | Agents and the operator | What it does alone and what it will not do | Phases I, J |
| 8 | The landscape | Model labs are suppliers; open tools compared on one table | Gap analysis |
| 9 | Open standards | The spec and the benchmark | `spec/`, `bench/` |
| 10 | Traction | Stars, users, contributors, videos made; only real numbers | Repository |
| 11 | Roadmap | The four horizons | `FUTURE-SCOPE.md` |
| 12 | What we are asking for | Contributors, credits, sponsors or partners, depending on the audience | Owner |

Rules: no market-size number without its source and date; no projection presented as a fact; every chart generated from `bench/` data; a one-page written version exists for people who read instead of watch.

## 9. Order of documentation work

| When | Documents |
|---|---|
| Phase A exit | `CHANGELOG.md`, testing guide, product brief, personas, test strategy, risk register |
| Phase B exit | `bench/` README and first results, performance report |
| Phase C exit | Architecture, ADR backfill, command reference, spec standard, "what things cost", adding a provider, threat model, draft README |
| Phase I exit | Assistant tutorial, adding a command, threat model update |
| Phase D exit | Footage tutorial, platform export how-tos |
| Phase E exit | Install tutorial, troubleshooting, accessibility report |
| Phase F exit | Hindi/Marathi tutorial, local-model how-to, sidecar guide, model registry |
| Phase J exit | Operator tutorial, responsible-use guide |
| Phase G exit | Plugin format, contributing guide update |
| Phase H | Final README in three languages, security, governance, conduct, support, privacy, release guide, technical report, presentation, docs check script |
