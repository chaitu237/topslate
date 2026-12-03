# ADR 0003: Time is an integer: flicks

- **Status:** Accepted; built.
- **Sources:** D-023, D-082

## Context

Exact for every supported frame rate (24, 25, 30, 48, 50, 60) and for audio sample rates, so cuts never drift and a scene's length never differs by a rounding error between preview and export.

## Decision

All time in the program is an integer count of 1/705,600,000 s. Floating-point time exists only in the spec file's `duration_sec`, and is converted once, at the edge, to milliseconds.

## Consequences

Conversions are written out where the spec meets the project. Humans read seconds; the program prints them with one decimal.
