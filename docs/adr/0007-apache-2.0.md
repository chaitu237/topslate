# ADR 0007: Apache-2.0

- **Status:** Accepted; in force.
- **Sources:** Owner's choice, 2026-11-12; `LICENSE`, `NOTICE`, `REUSE.toml`, `deny.toml`

## Context

A permissive licence with a patent grant lets anyone use and extend the standard and the tools. The decision log's D-121 records that the project may be open source and does not itself pick the licence; the owner picked it in the repository files.

## Decision

The code is under the Apache-2.0 licence, contributions need a sign-off (Developer Certificate of Origin), and `cargo deny` allows only compatible licences. No code is taken from GPL, AGPL or unlicensed projects. Documentation text will be CC BY 4.0, the spec text CC BY 4.0 and the schema Apache-2.0 (`docs/plan/DOCS-PLAN.md`).

## Consequences

Codec patents are not covered by the licence (H.264, AAC); on macOS the system's encoders are used, and other platforms need legal advice first. The copyright holder named in `NOTICE` is still to be confirmed (owner question 7).
