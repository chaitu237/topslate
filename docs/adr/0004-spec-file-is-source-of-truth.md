# ADR 0004: The spec file is the script's source of truth

- **Status:** Accepted; built and published.
- **Sources:** D-026, D-085, D-086, D-087, D-089, D-095

## Context

People and programs can read and write a script without the program; an edit that only changes a trim or a marker must not reopen approval; research must be able to write scenes without invalidating itself. The format is published in `spec/SPEC.md` with a promise that old files open (task C8).

## Decision

A video's brief and script live in a plain `video.spec.md` (YAML front matter and Markdown). The project database holds the production. Two digests (brief, script) decide what an edit invalidates. An approval counts only while the script digest still equals the one that was approved. The spec file is written before the database on a script edit; opening a project never applies a changed file by itself.

## Consequences

Front-matter comments are lost when the program rewrites the file (D-089). The digests are part of the format and are pinned by a test: changing how they are computed would stop every earlier approval counting.
