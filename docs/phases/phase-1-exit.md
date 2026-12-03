# Phase 1 — exit check

- **Date:** 2026-11-12
- **Branch:** `phase-1-headless` (local only; nothing pushed or merged)
- **Gate:** `scripts/check.sh` passes: formatting, lints as errors, all tests, licence and advisory check, brand check. The media helper (`tools/ffmpeg/build.sh`) must be built first.
- **Final review:** the author's own self-review (no independent reviewer, at the owner's instruction).

## Exit criteria (design, section 11)

| Criterion | Status | Proof |
|---|---|---|
| One command turns a spec file into a 60–90 s 1080p MP4, landscape and vertical, with pictures, camera moves, voiceover, music, captions and measured loudness | **Met** | `studio run samples/batteries-80s.video.spec.md --approve 1.00` made two 71.3 s files, 1920×1080 and 1080×1920, H.264 + AAC, checked independently with ffprobe. Real Gemini pictures (2752×1536), voice, music and heard word timings; loudness −14.5 LUFS against a −14 target, held to a true peak of −0.98 dBTP. Cost $0.7808, equal to the estimate. A second run made 0 and spent $0. Files: `samples/real-run/` (git-ignored) |
| The same command on a 10-minute spec with stand-in providers stays within the memory targets | **Met** | `scripts/measure-long.sh`: 615.8 s of video, peak 887 MB (target 1.5 GB), 1080p exports at 8.3× and 8.4× real time; a 15-minute run peaked at 597 MB. [phase-1-measurements.md](phase-1-measurements.md) |
| Assumption: output quality is publishable | **Met, by the owner's judgement** | The owner watched the two files (2026-11-12) and judged them good enough to publish. No changes requested |
| Structured text and grounded research work against the live service | **Met** | One real `studio research` (4 scenes, 24 s): 19 claims, a script written into the spec, $0.0607. Found and fixed: Markdown headings were counted as claims, and the estimate assumed one search where several ran |
| Assumption: Gemini's models and prices match what the prototype assumed | **Met** | All seven prototype names exist; every price in `data/providers/gemini.toml` matched the live bill. [gemini.md](../provider-notes/gemini.md) |

## What exists

| Part | What it does |
|---|---|
| `studio-media` | FFmpeg and ffprobe as helper processes with time and size limits; files recognised by contents, not names; refuses a helper built with GPL or "nonfree" parts |
| `studio-render` | One compositor: picture with camera move, captions with the spoken word highlighted, contrast band, data callout, safe-zone guides; bundled fonts (Latin and Devanagari); picture cache with a byte budget |
| `studio-audio` | Streamed mix, ducking, fades, EBU R128 loudness and the gain that reaches the target without breaking the peak ceiling |
| `studio-export` | Two-pass MP4 export with ordered parallel rendering, a bounded queue, checks on the finished file, SRT and VTT, and nothing left behind on cancel or failure |
| `studio-providers` | Capability interfaces; free and priced stand-ins; the Gemini client (picture, speech, word timings, music, structured text, grounded research); a schema checker for model output |
| `studio-jobs` | Durable jobs: reuse of finished work, retries with waits, project and day spend caps, per-provider limits, redacted logs |
| `studio-pipeline` | Estimate, generate (and fit scenes to voices), render, research and storyboard, hand-edit sync of the spec file |
| `studio-cli` | `new`, `research`, `estimate`, `generate`, `render`, `run`, `status`, `doctor`, `key set/test/delete` |
| `studio-data` | Everything that is data: export presets, camera moves, caption style, audio levels, prompts, provider prices |

Tests: the whole workspace passes `scripts/check.sh` (241 tests, none touching the network).

## Review Focus from the plan

| Risk | Covered by |
|---|---|
| A provider answers with something other than what was asked | `a_web_page_an_empty_body_or_a_missing_picture_is_a_bad_response`, `a_provider_that_returns_a_web_page_instead_of_a_picture_fails_that_scene_only`, `a_storyboard_that_does_not_fit_the_schema_is_rejected_and_nothing_changes` |
| The run is interrupted | `an_interrupt_during_render_leaves_no_partial_file` (run five times), `cancelling_leaves_no_file`, `an_encoder_that_dies_leaves_no_file`, `running_it_again_reuses_everything` |
| Devanagari, emoji, very long words in captions | `devanagari_is_shaped_and_drawn`, `emoji_and_unknown_characters_are_reported_and_left_out`, `phrases_break_at_the_limit_and_keep_long_words_whole` |
| The estimate crosses a cap, or the provider keeps saying "slow down" | `crossing_the_cap_stops_before_anything_is_spent`, `the_project_cap_stops_before_the_call`, `transient_errors_are_retried_with_the_stated_waits`, `a_retry_after_of_an_hour_is_capped` |
| Awkward media and scenes | `a_portrait_picture_fills_a_landscape_frame_and_the_reverse`, `a_picture_with_odd_dimensions_renders`, `a_scene_with_no_narration_keeps_its_target_length_and_gets_no_voice`, `a_voice_longer_than_the_maximum_scene_is_clamped_and_reported` |

## Found in review and fixed

- **Hand edits to the spec file were never applied** (design 7.2a). Editing `video.spec.md` and re-running used the old script. Now `generate`, `research` and `render` first apply the edit as one undoable step, and a file that does not parse stops the work; `status` shows `spec: changed_on_disk`. Test: `a_hand_edit_to_the_spec_file_is_applied_before_work_and_a_broken_one_stops_it` and `an_edited_source_spec_is_not_silently_ignored`.
- **The newer Google key shape (`AQ.…`) was not in the log redactor's patterns.** Keys are still removed when registered, but an unregistered one would have been shown. Pattern added with a test.

## Not verified

- **How the provider reports a content refusal, and whether a 429 carries `Retry-After`.** Both shapes are handled and tested, but neither has been seen.
- **FFmpeg release signature** (checksum only), and a build run on any other Mac or macOS version.
- **Keyboard and screen-reader behaviour**: there is no interface yet.
- **No independent review.**

## Known limitations carried forward

- A scene's picture is one still with a camera move; generated video clips, footage, transitions and colour looks are phase 3.
- The vertical version crops around the centre of each picture; there is no per-scene focus point until a screen can set one.
- Music loops with hard joins every ~30 s of track; a crossfade comes with phase 3.
- Speech cost is recorded from the price file (the answer does not state seconds); a rejected storyboard is paid for by the provider and not counted in our spend record.
- The loudness check passes within 1 LU of target or when the peak limit held it lower; after AAC encoding the true peak can overshoot the −1.0 dBTP ceiling by a few hundredths of a decibel.
- The response body of a provider call is read into memory whole (capped when the length is stated).
- Day spend is kept in one small file under Application Support; two tools running at once can lose an update.
- The smoke test's scratch folder name in the system temp folder is predictable (process id).
- Public-release matters raised by the review documents (a project licence, source provenance, a bill of materials) are untouched; the owner has not chosen a licence.
