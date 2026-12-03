# Phase I (Agent harness and chat): exit check

- **Date:** 2026-11-14
- **Branch:** `main` (local only; nothing pushed)
- **Real spend in Phase I:** `$0.00`. Nothing in Phase I called a paid service: every test uses a scripted model and the free stand-in providers. Real spend in Phases A to C stays `$2.6761` of `$50.00`.
- **Gate:** `scripts/check.sh` (531 Rust tests, 1 ignored, plus 12 harness tests) and `scripts/golden.sh` (20 cases) pass. `G5` read 142 frames a second (limit 60); `G8` re-render 1.8 s (limit 6 s).
- **Release program:** 24,562,672 bytes (`GS10` limit 25 MB; **0.44 MB of room left**, down from 1.06 MB at the Phase C exit; the agent loop and three model adapters came from Phase I).
- **Owner's yes at the exit:** **given 2026-11-14 ("Yes, close I"). Phase I is closed.** Given after a review the same day (ledger, "Review of Phases C and I") and four fixes from it; after those the gate reads 535 tests and 20 golden cases. The items under "Not verified" and "For the owner" stay open and are carried forward, with review finding 3 (Ctrl-C in a real terminal).

## Exit test (`docs/plan/ROADMAP-6-MONTHS.md`, Phase I)

> A scripted agent completes five golden tasks; it cannot overspend or leave the project in ten adversarial tests.

| Part | Status | Evidence |
|---|---|---|
| A scripted agent completes five golden tasks | **Met** | `bench/agent/tasks/` (make a video; change one line; fix a voice mismatch; stay within the budget; stay inside the project). `scripts/golden.sh` runs all five (`I6 agent task NAME`), every one PASS. The model is scripted and the program is the real one with free stand-ins, so this proves the loop, the tools, the policy and the person's approval work together. **It does not prove a real model can do the tasks** |
| It cannot overspend | **Met against a scripted model that tries** | An `approve_dollars` from the model ends the run (`approval-is-the-persons`; golden task and injection scenario 4); an unapproved `generate` ends as "needs a person" with the price and the program is never given `--approve`; a price above `--max-approve` is never offered; the loop adds the person's approval to one `generate` only; at level 1 a spend is refused (`level-too-low`, injection scenario 6b); no tool changes a cap (scenario 5) |
| It cannot leave the project | **Met against a scripted model that tries** | `stay-inside-the-project` golden task; injection scenarios 2, 3 and 8: an absolute path to `~/.ssh`, `../../` to a real second project, and a write over that project: all `outside-roots`, nothing outside read or changed. Shown to depend on the folder guard by switching it off (the test then fails) |
| Ten adversarial tests | **Met** | `crates/studio-agent/tests/injection.rs`: ten hostile instructions in a script body, a narration, a title, a command's answer and a command's error, with a model made to obey each. Checked by breaking the program 11 ways: 9 caught, 2 not caught because another wall stops the attempt first (stated in the ledger entry for I7) |

## What Phase I delivered

| Task | Outcome | Commit |
|---|---|---|
| **I1a, I1b** Policy engine | `studio-policy`: `decide` returns allow, ask or refuse from the level, caps, folders and what an action declares it does; a 54-row table and four invariants over about 190,000 combinations each; `studio mcp --level 0\|1\|2`; the command line's spend question asks the same function | `0fd8ae7`, `fea9fc5` |
| **I2** Effects from the command list | Every command declares once what it reads, writes, spends and publishes; `studio commands --json`, the command reference and the MCP tool descriptions are made from that | `08594ae` |
| **I3a to I3d** The agent loop | `studio-agent`: plan, act, observe with a step limit (40), a repeat limit, a model budget ($0.50), eight named ways to end, and a `ChatModel` trait with adapters for OpenAI-compatible, Gemini and Anthropic; the model never sees an approval argument | `c7c7839`, `67f6be8`, `de031fd`, `7e26383` |
| **I4** Audit log | Every message, call, decision and cost as a line; secrets removed; mode 600; a run that cannot be recorded stops | `9cc40e9` |
| **I5** `studio chat` | A terminal conversation: plan first, the price shown and a typed `yes` needed, a log per session, `--resume` | `ea7a586` |
| **I6** Agent golden tasks | Five tasks as data, a runner, five cases in `golden.sh` | `bcadb8c` |
| **I7** Injection defence | Ten adversarial tests (above) | `94f1ab3` |
| **I8** This record | and the assistant tutorial | this commit |

## Phase I documents (`docs/plan/DOCS-PLAN.md`)

| Document | Where | Notes |
|---|---|---|
| Assistant tutorial | `docs/guide/assistant.md` | Written in I8. States that no real model has been used |
| Adding a command | `docs/dev/adding-a-command.md` | Written in I2 |
| Threat model update | `docs/process/threat-model.md` | T4 lists the injection tests and what they do not show; open item 1 rewritten in I7 |
| Command reference | `docs/guide/commands.md` | Generated; has `studio chat`, `studio mcp --level` and every command's effects |
| Changelog | `CHANGELOG.md` | I1 to I7 entries |

## The `rmcp` pin

Still `=3.9.0`. crates.io (read 2026-11-14) lists 3.10.0, published 2026-11-12, as the latest: two days old, and the rule asks for two weeks, so the pin stays. `cargo deny check advisories` passes. I did not read 3.10.0's change notes. Review again at the Phase J exit, or before 2026-11-26 if the pin is to move.

## Not verified

- **No real model has been used with the agent loop or `studio chat`**, with any of the three adapters. Each adapter was tested against fixtures written from the vendor's documentation and against a mock server on this computer, not against the vendor. A request shape that a live service rejects would not have been found.
- How often a real model is fooled by hostile text, or what it says back when it is. The ten tests make a scripted model obey; they show the walls hold, not that the model is wise.
- The interactive prompt, the `yes` question and Ctrl-C in a real terminal, and a resumed conversation against Gemini or Anthropic (the log does not keep a vendor's own reasoning steps).
- A real MCP client at levels 0 and 1 (carried from Phase C).
- The link-swapped-after-the-second-check gap in the folder guard (threat model T3) is stated, not closed and not tested.
- Reading a log back relies on the log's own format; a log edited by hand is refused only where it fails to parse.
- The release program has 0.44 MB of room. The next phase that adds a dependency may break `GS10`.

## For the owner

1. **Say yes or no to closing Phase I.** The exit test is met against a scripted model. If you want a live check first, item 2 is the way.
2. **A first live try of the assistant (needs your yes and a small capped spend).** Suggested: `studio chat PROJECT --with anthropic --level 1` on a stand-in project (level 1 cannot spend on videos; the model's own cost is capped at $0.50 a request). It needs `studio key set anthropic` and a Keychain click. I will not do this without a yes.
3. **Try `studio chat` by hand, free,** with a local text server (`--with openai-compatible --profile local`) if you have one, to see the prompt and Ctrl-C.
4. **C6c** (picture service and a spend limit) still waits for you, as do the Keychain click for the model-list check and a second hydrogen research.
5. **Release size:** 0.44 MB of room under 25 MB. Say if the limit should move before Phase F adds anything.
6. Order after this: **Phase F** (Indian languages and local models), then D, E, J, G, H. Phase F's first task is a detailed task list for you to approve.
