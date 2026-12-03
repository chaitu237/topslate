# ADR 0006: The interface will be Dioxus, drawn by the Mac's web view

- **Status:** Accepted; not built.
- **Sources:** D-022, D-077, D-090

## Context

All code stays Rust; the web view gives real screen-reader, keyboard and text-scaling support. Measured in phase 0: 60 frames per second at 960 by 540 with no frame slower than 24 per second.

## Decision

The desktop app will be written in Dioxus (Rust), using the system web view; frames travel from the engine to the interface as raw pixels over a custom protocol. Dioxus's newer renderer without a web view is a later option.

## Consequences

**Not built yet.** No line of the desktop app exists; this decision has only the phase 0 experiment behind it. It is revisited when the app is started (Phase E).
