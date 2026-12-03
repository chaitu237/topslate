# Decision records

One page per decision that shapes the code: context, decision, consequences. They are written from the decision log (`docs/decisions/decision-log.md`, which is the owner's and is not edited here), the plan and the code as of 2026-11-14. Where a decision is not built yet, its record says so.

| # | Decision | Status |
|---|---|---|
| 0001 | [Rust for everything](0001-rust-for-everything.md) | Accepted; built (17 crates). |
| 0002 | [FFmpeg runs as a helper process](0002-ffmpeg-runs-as-a-helper-process.md) | Accepted; built. |
| 0003 | [Time is an integer: flicks](0003-time-is-an-integer-flicks.md) | Accepted; built. |
| 0004 | [The spec file is the script's source of truth](0004-spec-file-is-source-of-truth.md) | Accepted; built and published. |
| 0005 | [Money has one gate](0005-money-has-one-gate.md) | Accepted; built. |
| 0006 | [The interface will be Dioxus, drawn by the Mac's web view](0006-interface-in-dioxus.md) | Accepted; not built. |
| 0007 | [Apache-2.0](0007-apache-2.0.md) | Accepted; in force. |
| 0008 | [Local models will run as sidecar programs](0008-local-models-as-sidecars.md) | Accepted; not built. |
| 0009 | [One policy engine for every agent action](0009-one-policy-engine.md) | Accepted; built for the MCP server and the command line (I1); the assistant and operator do not call it yet. |
| 0010 | [A segment cache: one kept piece per scene](0010-segment-cache.md) | Accepted; built. |

The list is the ten decisions named in `docs/plan/DOCS-PLAN.md`. A new decision gets the next number and a page of the same shape.
