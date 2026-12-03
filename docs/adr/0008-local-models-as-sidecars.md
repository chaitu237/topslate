# ADR 0008: Local models will run as sidecar programs

- **Status:** Accepted; not built.
- **Sources:** `docs/plan/MASTER-PLAN.md` Phase F (F1); D-015, D-075

## Context

The same reason as ADR 0002: a model that crashes or hangs must not take the program down, and models change faster than releases.

## Decision

A local voice or recogniser will be a separate program the studio talks to by JSON over standard input and output, with a health check, a declared cost and memory use, and no automatic download of any model. The one local thing that exists today is a text server reached over the OpenAI protocol (`--text-provider local`).

## Consequences

**Not built yet.** The sidecar protocol is task F1; this record fixes the direction only. The Hindi and Marathi cloud voices were rated 2 of 5 (A8), which is why Phase F was moved ahead of Phase D.
