# Requirements Traceability

Maintained from `docs/plan/MASTER-PLAN.md` (Part 3 Golden Standards and Part 5) and `docs/plan/PROGRESS.md`. Maps each product promise to its task, automated tests, and golden case.

| ID | Requirement / Golden Standard | Task(s) | Automated test(s) | Golden case / gate | Status |
|---|---|---|---|---|---|
| `GS1` | Estimate equals the bill (exact on stand-ins; never low on real runs) | `P1` | `the_estimate_matches_what_is_then_spent_and_drops_to_zero_afterwards` | `G2a`, `G4d` | Met |
| `GS2` | Paid runs stop without `--approve`; caps block before spend | `P1` | `without_approval_a_paid_run_stops_with_code_3_and_spends_nothing`, `crossing_the_cap_stops_before_anything_is_spent` | `G1`, `G4c` | Met |
| `GS3` | Re-running makes 0 jobs and spends \$0; project remembers options | `P1`, `A1` | `running_it_again_reuses_everything`, `a_project_remembers_how_it_was_made` | `G3`, `G6` | Met |
| `GS4` | Rewording one line rebuilds only that scene's dependent jobs | `P1` | `changing_one_narration_remakes_only_that_scene` | `G4d` | Met |
| `GS5` | Hand edits in `video.spec.md` are synced before work and never lost | `P1`, `R1` | `a_hand_edit_to_the_spec_file_is_applied_before_work_and_a_broken_one_stops_it`, `a_script_edit_never_overwrites_a_hand_edit_nobody_has_accepted` | `G4e` | Met |
| `GS6` | Stale voices block render; camera edits keep pictures; strict voice check | `R1`, `A2`, `A6` | `render_refuses_a_scene_whose_narration_changed_after_its_voice_was_made`, `changing_a_camera_move_makes_nothing_new`, `a_strict_voice_check_fails_a_scene_whose_number_was_said_wrongly`, `voice_check_choice_is_remembered` | `G4b`, `G7` | Met |
| `GS7` | Finished MP4 passes streams, dimensions, duration, loudness, and pre-render checks | `P1`, `R1`, `A5` | `exports_a_playable_mp4_that_passes_its_own_checks`, `render_refuses_a_scene_shorter_than_its_voice`, `long_silence_after_a_voice_is_a_warning_and_does_not_stop_the_render`, `render_refuses_when_a_voice_or_music_file_is_gone` | `G2b` | Met |
| `GS8` | Cold render of the real 12-scene project `<= 15 s` (restated 2026-11-13); never below 60 fps in golden | `P1`, `M1`, `B2`–`B7` | `bench/` task `render-cold` | `G5` (cold render, `113` to `144 fps`), `G8` (one-scene re-render `1.9 s`, limit `6 s`) | Met (`12.6 s`) |
| `GS9` | Peak render memory `<= 400 MB` (restated 2026-11-13) | `P1`, `M1`, `B4`–`B6` | `bench/run.py` | `bench/RESULTS.md`: `317 MB` render only; whole real run `433 MB` (`/usr/bin/time -l`) | Met for the render |
| `GS10` | CLI binary `<= 25 MB` with no external runtime beyond FFmpeg helper | `P1`, `A7` | Build artifact check | `target/release/topslate` (`20.7 MB` / `19.7 MiB` after `A7`) | Met |
| `GS11` | Test count never drops; `>= 285` required for Phase A exit | `A1`–`A9` | Workspace test suite (`scripts/check.sh`) | `287 passed, 1 ignored` (measured `A7`, commit `18056f1`) | Met |
| `GS12` | Captions display script words aligned to audio; reading time counts graphemes | `M1/T2`, `A3` | `captions_show_the_script_and_a_misheard_word_is_reported`, `reading_time_counts_what_a_reader_sees_not_code_points` | `A3` in `scripts/golden.sh` | Met |
| `GS13` | Devanagari & Indian scripts shaped cleanly; undrawable glyphs block render | `P1`, `A4`, `A7` | `devanagari_is_shaped_and_drawn`, 8 `A7` script tests, `render_refuses_text_no_bundled_font_can_draw` | 9 blessed `caption_*.png` refs (Devanagari + Bengali, Tamil, Telugu, Gujarati, Kannada, Malayalam, Gurmukhi, Odia) | Met |
| `GS14` | No `unsafe`, permissive licences only, brand strings isolated | `P0`, `P1` | `brand_values_come_from_brand_toml` | `scripts/check.sh` (`clippy`, `cargo deny check`, brand grep) | Met |
