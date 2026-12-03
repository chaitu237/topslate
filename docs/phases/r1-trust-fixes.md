# R1: trust fixes

Date: 2026-11-12. Full check green: 255 tests, 0 failed, formatting, lints, licence checks.
Each fix has a test that failed before the fix (shown below), except where noted.

| # | Finding | Fix | Test that now guards it |
|---|---|---|---|
| 1 | A script edit overwrote a hand edit to `video.spec.md` | Writing the spec file is refused (`SpecChangedOnDisk`) while an unaccepted or unreadable hand edit is in it; accepting it first lets the edit through | `a_script_edit_never_overwrites_a_hand_edit_nobody_has_accepted` (failed before) |
| 2 | Changed narration still rendered with the old voice and captions | Render is blocked (`StaleVoice`) when a voice was made from other words than the narration now holds; making the voices again clears it | `render_refuses_a_scene_whose_narration_changed_after_its_voice_was_made` (failed before) |
| 3a | Parallel jobs could pass a project cap | The running record is saved while the cap check is held; the day total is written before the in-flight estimate is dropped | `jobs_running_together_cannot_pass_the_project_cap` — **see caveat 1** |
| 3b | Two ledger instances lost spending updates | The day ledger takes a file lock | `two_ledgers_on_one_file_lose_no_spending` (failed before) |
| 5 | Loudness check accepted any peak above −1.5 dBTP | Pass needs a true peak under the ceiling and loudness within 1 LU, or quieter only when held by the ceiling; too loud never passes. A file that fails is saved as `*.failed-checks.mp4` | four unit tests in `check.rs` (two failed against the old rule); the renaming has **no test, caveat 2** |
| 6 | Reuse ignored the provider and whether the file still existed | The provider is in the key; a result naming a stored file is reused only while the file is there | `the_key_changes_with_the_provider`, `a_result_whose_file_is_gone_is_made_again` (both failed before) |
| 7 | The helper time limit was not hard | A watchdog stops a silent helper at the limit | `a_helper_that_stops_answering_is_cut_off_at_the_time_limit` (a 1 s limit held the caller 30 s before) |
| 8 | The upgrade backup could miss committed data | Backup made with `VACUUM INTO`, built under another name, then moved into place | `the_backup_holds_everything_committed_even_while_another_reader_is_open` (failed before) |
| 9 | One provenance record per content hash | Format 3: one record per source of a file | `the_same_bytes_from_two_sources_keep_both_provenance_records` (failed before) |

Format 3 means projects made by this build cannot be opened by older builds. The earlier formats are upgraded on open, with a backup.

## Caveats

1. **3a did not reproduce.** The earlier probe (11 of 24 jobs through a cap that holds 10) could not be rebuilt on real threads, with 24 or 200 jobs. The code fix removes a window that exists by reading; the test is a guard that has never failed, not proof.
2. **The `*.failed-checks.mp4` naming is untested**, because a failing export cannot yet be forced from a test.
3. **Finding 2 covers voices only.** A picture made from the old narration is still reused; it is not flagged.
4. **Finding 4 is open** (a provider can bill and the program lose the result in the same call). It is a design question, not a bug fix: it needs a record written before the call and a way to recover afterwards.
5. **Finding 10 (accessibility) is untouched.** It needs a real VoiceOver session.
6. The warning "narration too fast" can print two identical numbers (rounding); not fixed.
