# Phase C (Agents and providers): exit check

- **Date:** 2026-11-14
- **Branch:** `main` (local only; nothing pushed)
- **Real spend in Phases A to C:** `$2.6761` of `$50.00`. Nothing was spent in Phase C itself except the earlier new-model test (`$0.2761`, 2026-11-13).
- **Gate:** `scripts/check.sh` (410 Rust tests, 1 ignored, plus 12 harness tests) and `scripts/golden.sh` (15 cases) pass. `G5` read 78 frames a second on this run with the machine busy (145 on a quiet run); its limit is 60.
- **Release program:** 23,940,416 bytes (`GS10` limit 25 MB; 1.06 MB of room).
- **Owner's yes at the exit:** **given 2026-11-14 ("Yes, close C"). Phase C is closed.** The items under "Not verified" and in "For the owner" stay open and are carried forward.

## Exit test (`docs/plan/MASTER-PLAN.md`, Phase C)

| Part | Status | Evidence |
|---|---|---|
| A scripted MCP session does estimate, approve, run, status | **Met, with a hand-written client** | `crates/studio-cli/tests/mcp.rs`, against the real program with stand-ins: initialize; the seven tools listed; `estimate`; `generate` without approval returns the price and makes nothing; an approval above the ceiling is refused; an approved `generate` spends exactly the estimate; `render` passes its checks; `status` reports. **Not tried with a real MCP client** (Claude Code or an inspector); free to try, see "For the owner" |
| Three path-escape attempts are refused | **Met** | `crates/studio-mcp/tests/guard.rs`: `..`, an absolute path outside, a link inside the root pointing outside, a sibling folder whose name starts with the root's, a non-project, and a project swapped for a link after the first check. `crates/studio-cli/tests/mcp.rs` repeats five bad paths against five tools. **One gap is stated, not closed:** a link swapped after the second check is still followed (threat model T3) |
| A retired model name fails at start with a clear message | **Met against a mock list; not against the real provider** | Five mock-provider tests in `crates/studio-cli/src/commands/models.rs` (complete list, voice gone, text gone with the `--text-model` hint, nothing to replace it, provider down). The real model list was not re-read after C4, because the rebuilt program waits for a macOS Keychain click. The call itself is the one `studio key test gemini` has used |
| A run completes on the second provider | **Met in parts, and the parts are not a whole provider** | There is no second provider that does everything. Pictures from a folder (`C6a`): the sample spec runs end to end with your pictures and stand-in voices (`the_same_spec_completes_with_the_creators_own_pictures_and_uses_them`). Text from an OpenAI-compatible service (`C6b`): research and the script complete against a small server on this computer (`research_and_the_script_can_come_from_a_text_server_of_the_creators_own`). **Not run against a real local model or a cloud service, and no cloud service is listed.** Voices, word timings and music still have only Gemini and the stand-ins |
| `golden.sh` green | **Met** | 15 of 15 |

## What Phase C delivered

| Task | Outcome | Commit |
|---|---|---|
| **C1** One command list | `studio commands --json`, read from the same definitions the program parses with | `6bc9848` |
| **C2a, C2b** MCP server | `studio-mcp` (path guard, argument checks, command runner) and `studio mcp --root DIR [--max-approve]` on `rmcp =3.9.0`: seven tools, none that deletes, changes a limit or reads the key | `27eb023`, `b622f3d` |
| **C3** Files for users' agents | `skill/SKILL.md`, `skill/AGENTS.md`, a test that every command they name exists | `60eae95` |
| **C4** Provider facts as data | model families and tested languages in `data/providers/gemini.toml`; the provider's model list checked before `generate`, `run`, `research`; `doctor` reports it | `7dc45f9` |
| **C5** Mismatch policy | `--if-unavailable upgrade\|downgrade\|stop` for a text model or picture size | `5fea7b8` |
| **C6a** Your own pictures | `--pictures FOLDER`: free, one image per scene | `f526f77` |
| **C6b** OpenAI-compatible text | `--text-provider NAME`; `docs/dev/adding-a-provider.md` | `243b8ca` |
| **C6c** Picture aggregator | **Not done: waits for the owner** (which service, and a spend limit). The ledger marks it `[!]` | |
| **C8** Publish the spec | `spec/SPEC.md`, JSON Schema, five examples (Hindi and Marathi among them), `studio spec check`; newer formats refused, old files pinned | `0ce7000` |
| **C9** This record and the Phase C documents | below | this commit |

Also done in Phase C and not in the plan: the new Gemini text models and a research estimate that follows how much each model writes (2026-11-13); the schema checker accepts `type` lists; a fix in this task for `spec_write` writing through a link left at its temporary name (found while writing the threat model, with a test that failed first).

## Phase C documents (`docs/plan/DOCS-PLAN.md`)

| Document | Where | Notes |
|---|---|---|
| Architecture | `docs/dev/ARCHITECTURE.md` | Layers, crates, one run step by step. The desktop app and everything after Phase C are named as not built |
| Decision records, backfilled | `docs/adr/` (ten) | Three are "accepted, not built" and say so: the interface (Dioxus), local-model sidecars, the policy engine |
| Command reference | `docs/guide/commands.md` | Generated from the program; `crates/studio-cli/tests/docs.rs` fails if it drifts |
| Spec standard | `spec/SPEC.md` and `spec/video.spec.schema.json` | Named differently from `DOCS-PLAN.md`'s `spec/README.md` and `spec/schema.json`; the content is the same |
| What things cost | `docs/guide/what-things-cost.md` | Generated from `data/` and a real estimate; the measured figures are named as measured |
| Adding a provider | `docs/dev/adding-a-provider.md` | Written in C6b, covers C6a |
| Threat model | `docs/process/threat-model.md` | States the link-swap limit and the `rmcp` pin review |
| Draft README | `README.md` | 99 lines; every command shown was run on 2026-11-14 |
| Risk register review | `docs/process/risk-register.md` | R1 and R8 updated; R11 to R14 added |
| Changelog | `CHANGELOG.md` | C3, C5, C6a, C6b, C8, C9 added |

## The `rmcp` pin

Pinned to `=3.9.0`. crates.io (read 2026-11-14) lists 3.10.0, published 2026-11-12, as the latest. It is two days old, and the pin rule asks for two weeks, so the pin stays. `cargo deny check advisories` passes. I did not read 3.10.0's change notes. Review again at the Phase I exit.

## Not verified

- A real MCP client was never connected.
- The real provider's model list was not read by the C4 check, and no model is withdrawn today, so the replacement policy (C5) was never exercised against a real list.
- The OpenAI-compatible adapter was tested against fixtures written by hand from the documented shape, not recorded from a live server; no Ollama was installed and no cloud service was called.
- The Hindi and Marathi example scripts were written by me, not by a native speaker; the program renders them, which says nothing about the language.
- The JSON Schema was checked with this program's own small checker and a key-for-key test against the code, not with a full JSON Schema validator.
- The spec parser was not fuzzed, and a spec read from the command line has no size limit.
- Whether the stated link-swap gap can be exploited in practice was not tried.

## For the owner

1. **Say yes or no to closing Phase C.** The exit test is met in the parts above and unmet or untested in the parts listed under "Not verified". If you want the real-client and real-list checks first, they are the three items below.
2. **Try the server with a real agent, free:** `claude mcp add studio -- <path to studio> mcp --root <a folder of projects>`, then ask it to estimate and run a stand-in project (add `--stand-in` in the prompt).
3. **Click Always Allow on the Keychain prompt** for the rebuilt program, so the model-list check, a second `gemini-4-hydrogen` research (about $0.20, inside the $3 test limit) and `studio doctor` can be run for real.
4. **C6c:** choose the picture service and a spend limit, or say to drop it from Phase C.
5. **Questions still open in the ledger:** 4 (the second provider: answered in practice by C6b; confirm), 6 (the product name), 7 (the copyright holder in `NOTICE`), 10, 18.
6. Someone who reads Hindi and Marathi should look at `spec/examples/hindi-explainer.video.spec.md` and `marathi-explainer.video.spec.md` before they are shown to anyone.
