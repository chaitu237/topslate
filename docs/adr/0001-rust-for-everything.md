# ADR 0001: Rust for everything

- **Status:** Accepted; built (17 crates).
- **Sources:** D-001, D-002, D-021

## Context

The prototype was a wide, shallow web app whose render, save and publish were labels. A single compiled language gives one build, memory safety without a garbage collector for long renders, and a command line and agent server that share the engine's code. `unsafe` is forbidden by the workspace lints.

## Decision

Rebuild the studio in Rust, interface included, with one engine behind every front end. The command line, the agent server and the planned desktop app call the same engine; no logic lives in a front end.

## Consequences

One language to learn for every part. Slower to write than a script language. Anything needing another language (the FFmpeg helper) is a separate program, see ADR 0002.
