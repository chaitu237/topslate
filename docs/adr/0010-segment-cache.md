# ADR 0010: A segment cache: one kept piece per scene

- **Status:** Accepted; built.
- **Sources:** Task B3; `docs/phases/phase-b-exit.md`

## Context

A one-scene change must not redraw the whole video. Measured on one machine (Apple M4, 2026-11-13): a re-render after one change takes 2.3 s, against 9 to 10 s before; a cold render takes 12.6 s, about 37 percent slower than before, because each piece starts its own encoder.

## Decision

An export draws and encodes each scene as its own piece, keyed by the compositor version, the project fingerprint, the scene, its captions and the preset, and joins the pieces with the sound without encoding again.

## Consequences

Output is not byte-identical to a single-pass encode (decoded frames equal the pieces' own, tested). The media helper had to be rebuilt with FFmpeg's `concat` reader. A change to how frames are drawn must raise the compositor version, or old pieces would be reused.
