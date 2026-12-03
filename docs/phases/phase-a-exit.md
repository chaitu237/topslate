# Phase A — exit check

- **Date:** 2026-11-13
- **Branch:** `main` (local only; nothing pushed)
- **Real spend in Phase A:** `$0.00` of `$10.00`
- **Gate:** `scripts/check.sh` and `scripts/golden.sh` pass cleanly after all Phase A changes (`tools/ffmpeg/out/bin` built first).
- **Binary size:** `target/release/studio` is `20,693,616` bytes (~`20.7 MB` / `19.7 MiB`, including all 10 bundled font families; limit `<= 25 MB`).

## Exit criteria (`docs/plan/MASTER-PLAN.md`, Part 5)

| Criterion | Status | Proof |
|---|---|---|
| All Phase A tasks (`A1`–`A9`) done | **Met** | `A1` (`6bef411`), `A2` (`217bd67`), `A3` (`37f679b`), `A4` (`48e4470`), `A5` (`14c0d46`), `A6` (`5d19d97`), `A7` (`18056f1`), `A8` (owner verdict 2026-11-13), `A9` (this record) |
| `scripts/golden.sh` has cases for A1, A2, A3 | **Met** | `G6` (retry with no flags makes 0 jobs), `G7` (camera change makes 0 jobs and spends `$0`), `A3` (Hindi line passes at `3.0 s` and warns `narration_too_fast` at `2.0 s`). All 14 checks pass; `G5` measured at `204 fps` (`1,467` frames in `7.2 s`) on this Apple silicon Mac (`2026-11-13`) |
| Workspace test count >= 285 | **Met** | `287 passed, 0 failed, 1 ignored` (`studio_secrets::keychain::tests::keychain_round_trips`, which touches real macOS Keychain) in `scripts/check.sh`, offline with zero network calls (up from 241 at Phase 1 exit) |
| Owner listening test of Hindi and Marathi samples (`A8`) | **Met (verdict recorded; bar not met)** | Owner listened to `samples/real-run/language-test/hindi.mp4` and `marathi.mp4` (`2026-11-13`): both rated pronunciation `2/5`, tone `3/5`, `usable: no` (Phase A bars: Hindi >= 4, Marathi >= 3.5). Per `MASTER-PLAN.md` (`A8`), **Phase F moves ahead of Phase D** |
| Owner approves closing Phase A (`A9`) | **Met** | Owner instructed (`2026-11-13`): close Phase A (`A9`) only and pause before running `B1` |

## What Phase A delivered

| Task | Outcome | Commit |
|---|---|---|
| **A1** Remembered options | `estimate`, `generate`, and `run` persist `voice`, `language`, `image_size`, `music`, and `transcribe` per project (`studio-store` `meta` table); added `--music` / `--transcribe` overrides. Also fixed a busy-machine helper exit race (`7d4a7b0`) | `6bef411` |
| **A2** Camera changes keep pictures | Added `data/prompts/image.v2.txt` without camera framing instructions (retaining `image.v1.txt`). Changing a camera move remakes `0` pictures (`G7`) | `217bd67` |
| **A3** Grapheme-cluster reading time | `min_read_time` (`studio-core/src/captions.rs`) counts `unicode-segmentation` grapheme clusters instead of Unicode scalar code points, removing false "too fast" warnings caused by Devanagari combining marks | `37f679b`, `738f2e9` |
| **A4** Block undrawable scripts | `Engine::problems` (`render`) returns `Blocking` naming missing characters and scenes before encoding starts; emoji are refused until explicitly supported | `48e4470` |
| **A5** Pre-render safety checks | Unified `status` and `render` on `Engine::problems`: blocks voice longer than scene (or 600 s clamped voices) and missing picture/voice/music files on disk; warns when trailing silence after voice exceeds 3 s | `14c0d46` |
| **A6** Strict voice check | Added `--voice-check warn\|block` (default `warn`, remembered per project via A1); `block` fails `generate` and stops `run` when any script word is `Missing` or a number is misheard (`Changed { number: true }`), naming scene and mismatches | `5d19d97` |
| **A7** Eight more Indian scripts | Bundled pinned OFL-1.1 Noto Sans variable fonts (`tools/fonts/fetch.sh` + `OFL.txt`) for Bengali, Tamil, Telugu, Gujarati, Kannada, Malayalam, Gurmukhi, and Odia (`NotoSansOriya`); 8 owner-approved reference tests in `crates/studio-render/tests/text.rs` | `18056f1` |
| **A8** Hindi & Marathi listening verdict | Owner scored both `samples/real-run/language-test/hindi.mp4` and `marathi.mp4` at pronunciation `2/5`, tone `3/5`, `usable: no`. Triggered the plan rule moving **Phase F** ahead of **Phase D** | recorded in ledger |
| **A10** Strict check fails an unchecked voice | Added after the close, from the owner-requested review of Phase A (2026-11-13). With `--voice-check block`, a scene whose voice could not be compared with the script (word timings off, voice too long to transcribe, transcription failed) now fails and says why; before, it passed silently. Owner chose "fail the scene". Test `a_strict_voice_check_fails_a_scene_whose_voice_could_not_be_checked`; test count 288 | `4d4a60f` |
| **A9** Phase A exit & docs | Phase A exit report (`docs/phases/phase-a-exit.md`) and Phase A documentation set from `docs/plan/DOCS-PLAN.md` (`CHANGELOG.md`, `testing.md`, `product-brief.md`, `personas.md`, `test-strategy.md`, `risk-register.md`, `traceability.md`) | — |

## Key rulings carried forward from Phase A

1. **Per-script reading rate calibration (`A3`):** `23.5` visible characters/second remains a constant in `studio-core` so `validate` keeps a clean signature until per-script calibration happens in **Phase F** (`F0`), when rates will move into `data/captions.toml`.
2. **Emoji refusal (`A4`, `A7`):** Owner confirmed (`2026-11-13`) keeping emoji refused with a clear blocking error rather than downloading a separate emoji font; `render_refuses_text_no_bundled_font_can_draw` tests this with `'🔋'`.
3. **Strict voice mismatch scope (`A6`):** `VoiceCheck::Block` fails on missing words or misheard numbers, while non-number spelling differences remain warnings.
4. **Phase ordering change (`A8`):** Because current cloud Hindi and Marathi voices scored below bar (`2/5` pronunciation, `3/5` tone, `usable: no`), the phase schedule is updated from `A → B → C → I → D → E → F → J → G → H` to **`A → B → C → I → F → D → E → J → G → H`**.

## Added after the close (2026-11-13)

The owner asked Claude Code / Fable 5.2 to review the Phase A work. The review and its findings are in `docs/plan/PROGRESS.md` ("Review of Phase A"). One finding became task `A10` (table above). After `A10`: `scripts/check.sh` 288 passed, 0 failed, 1 ignored; `scripts/golden.sh` all 14 cases. The numbers elsewhere in this record (287 tests, binary size) are as measured at the close and were not re-stated.

## Not verified

- **`A10`, very long voices:** a voice longer than the transcriber's limit is failed under `--voice-check block` by the same code path, but no test makes a voice that long.

- **Native-reader wording and reading-speed review (`A7`, `A3`):** The owner inspected and approved all 8 newly bundled script PNGs for visual shaping (`A7`), and automated reference tests pass, but native-speaker review of sample text naturalness and calibrated reading speed for Hindi, Marathi, and the 8 scripts remains open for Phase F.
- **Interactive macOS Keychain prompt after `A7` font bundle growth:** Running `./target/release/studio doctor --json` with `STUDIO_KEYCHAIN=off` succeeded (`ok: true` for `data_files`, `fonts`, and `media_helper`). Because `target/release/studio` changed binary hash when bundling the 8 Noto fonts, running without `STUDIO_KEYCHAIN=off` in a macOS GUI session may ask once for Keychain permission (`Allow` / `Always Allow`); headless non-interactive runs cannot click that system dialog.
- **No independent multi-agent review:** Followed `AGENTS.md` Rule 8 (one agent at a time).

## Known limitations carried forward (beyond Phase 1)

- Hindi and Marathi cloud speech quality is not publishable (`A8`: pronunciation `2/5`, tone `3/5`); Phase F (local Indic voice + recogniser sidecars) is prioritized right after Phase I to solve this.
- Emoji or non-bundled scripts in narration or data callouts block rendering (`A4`); creators remove emoji or replace unsupported characters.
- Changing camera prompts in `A2` (`image.v2.txt`) causes projects created with `image.v1` to regenerate images once on their next run.

## Next step (paused before Phase B)

- Phase A is **closed**.
- **Paused before `B1`:** Although the owner pre-approved up to `$1.00` for one baseline real run on `samples/batteries-80s.video.spec.md`, the owner explicitly instructed (`2026-11-13`) to pause after closing Phase A and wait for the owner's explicit go-ahead before running `B1`.
