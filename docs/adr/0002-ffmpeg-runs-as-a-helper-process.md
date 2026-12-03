# ADR 0002: FFmpeg runs as a helper process

- **Status:** Accepted; built.
- **Sources:** D-028, D-029, D-091, D-098, D-101, D-116

## Context

A damaged or hostile media file can crash a decoder; in a separate process it cannot take the program with it, and the memory it used is returned when it exits. Licensing is simpler for a program that only starts another one. Measured on this machine: 8 times real time for 1080p hardware encoding, 25 ms to start a probe.

## Decision

FFmpeg and ffprobe are separate programs started by `topslate-media`, not libraries linked in. The product's build is made from source by a fixed recipe (`tools/ffmpeg/build.sh`): LGPL, no GPL or non-free parts, Apple's encoders. The program refuses a helper that reports GPL or non-free parts.

## Consequences

Every call has a start-up cost and every file crosses a pipe. A helper that is not built stops the program with the command that builds it. The Homebrew FFmpeg cannot be used for tests of what ships (D-101). The source archive is pinned by SHA-256; its signature is not yet verified (owed in a later phase).
