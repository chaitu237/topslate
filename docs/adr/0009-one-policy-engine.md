# ADR 0009: One policy engine for every agent action

- **Status:** Accepted; built for the MCP server and the command line's spending question (task I1). The assistant and the operator do not call it yet.
- **Sources:** `docs/plan/MASTER-PLAN.md` Phase I (I1); D-038, D-016

## Context

Several front ends and several kinds of agent would otherwise each grow their own rules, and the costliest mistakes (unasked spending, unattended publishing) must be stopped in one place that can be tested.

## Decision

Every action an assistant or an operator takes will pass one policy engine with autonomy levels 0 to 3. Spending and publishing need approval; publishing needs standing permission, an AI label and originality checks.

## Consequences

`topslate-policy` exists (I1): one pure function, tested as a 54-row table and by checks over every combination. The MCP server (`--level 0|1|2`) and the command line's "approve this price" question call it; the agent loop (I3) reaches it through the same tools. The assistant (chat, I5) and the operator (J2) do not exist yet, and publishing has no tool. `docs/process/threat-model.md` says what it does not cover (prompt injection is task I7; the audit log is I4).
