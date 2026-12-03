# Phase 0 — exit check

- **Date:** 2026-11-12
- **Branch:** `phase-0-foundations` (local only; nothing pushed)
- **Gate:** `scripts/check.sh` passes: formatting, lints with warnings as errors, 81 tests, licence and advisory check, brand check.

## Exit criteria (design, section 11)

| Criterion | Status | Proof |
|---|---|---|
| Prototype's core tests pass in Rust | **Met** | Time: `time::tests::*` (6). Even dimensions: `even_dimensions_round_down`. Word cues and read time: `captions::tests::*` (4). Split, trim, move, delete: `split_trim_move_delete_keep_the_timeline_contiguous`. Roll edit and markers: `roll_edit_keeps_total_and_clamps`, `markers_stay_sorted_and_clamped`. Snapshot diffs: `diff_counts_scenes_cameras_and_duration`. Spec as source of truth: `studio-spec` tests (17) |
| A project can be created, edited by commands, closed, reopened | **Met** | `create_then_reopen_restores_state` |
| Undo works across restart | **Met** | `undo_and_redo_survive_a_restart` |
| Spike 1 decided (preview path) | **Met** | [2026-11-preview-path.md](../decisions/2026-11-preview-path.md): 60 frames per second, no dropped frames |
| Spike 2 decided (FFmpeg packaging) | **Met** | [2026-11-ffmpeg-packaging.md](../decisions/2026-11-ffmpeg-packaging.md): a build with no GPL parts was made from source (6.2 MB + 6.0 MB, links only against macOS) and encodes 1080p at 8.4× real time |

## What exists

| Crate | Tests | What it does |
|---|---|---|
| `studio-brand` | 1 | The only place the product name and identifiers live |
| `studio-core` | 37 | Exact integer time, the project model, 14 edit commands each with an exact inverse, validation, word-timing estimate, diffs |
| `studio-spec` | 17 | Reads and writes the spec file, the two digests, approval, conversion to and from a project |
| `studio-store` | 21 | Project folder with SQLite, undo history that survives restart, spec-file sync, media import by hash, snapshots, format versions |
| `studio-secrets` | 6 + 1 | Keychain storage, a secret type that cannot be printed, log redaction. The extra test touches the real Keychain and was run once by hand |

## Review Focus from the plan

| Risk | Covered by |
|---|---|
| Spec file hand-edited into something invalid | `invalid_or_missing_spec_leaves_the_project_untouched` |
| Same project opened by two processes | `second_writer_with_a_stale_revision_is_refused`, `a_stale_store_cannot_undo_over_someone_elses_edit` |
| Project written by a newer version | `newer_project_is_refused_untouched` |
| Empty, one-word, unspaced or emoji-only narration | `split_handles_awkward_narration`, `word_cues_handle_degenerate_input`, `edits_never_panic_on_arbitrary_narration` |
| Missing or large media file | `failed_import_leaves_nothing_behind`, `import_is_content_addressed_and_idempotent` |

## Not verified

- No independent review: the owner asked for no subagents, so the final review was the author's own.
- VoiceOver was not run against the experimental timeline.
- The FFmpeg source archive was checked against a pinned checksum, not against FFmpeg's release signature (no `gpg` here).
- The FFmpeg build was only run on the baseline machine (macOS 26, Apple silicon); its macOS 13 minimum is set but not tried on an older system.
- Memory and speed targets (design 8.1, 8.6) cannot be measured until the renderer exists in phase 1.
- A file that exists but cannot be read (permissions) has no test of its own; the missing-file test covers the same error path.

## Known limitations carried forward

- Comments written in the spec file's front matter are lost when the app rewrites the file (D-089).
- If creating a project fails part-way, a partial folder is left behind.
- A secret's memory is not wiped when it is dropped.
