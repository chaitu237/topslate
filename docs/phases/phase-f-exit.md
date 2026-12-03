# Phase F (Indian languages and local models): exit record

- **Date:** 2026-11-15
- **Branch:** `main` (local only; nothing pushed)
- **Real spend in Phase F:** `$0.00`. No paid service was called. Every model ran on this computer. Real spend in all phases stays `$2.6761` of `$50.00`.
- **Downloads in Phase F**, each with the owner's yes written in the ledger:
  - whisper.cpp from Homebrew, about 44 MB with what it brought (Question 27);
  - `ggml-small.bin`, 488 MB (Question 27);
  - the voice's Python environment, 1.1 GB, and the tokenizer files, 3.1 MB (Question 29);
  - Indic Parler-TTS, 3.75 GB, downloaded with the owner's own Hugging Face sign-in (Question 29);
  - Qwen3-8B, 5.0 GB (Question 33).

  The hash of every model file was checked against the publisher's list.
- **Gate:** `scripts/check.sh` (619 Rust tests, 3 ignored, plus 12 harness tests) and `scripts/golden.sh` (23 checks, all PASS) pass, run 2026-11-15. The 3 ignored tests each need a real model or the Keychain and were run by hand when written. `G5` read 147 frames a second (limit 60); `G8` re-render 1.7 s (limit 6 s).
- **Release program:** 21,360,224 bytes (`GS10` limit 25 MB; **3.64 MB of room**). At the Phase I exit it was 24.56 MB with 0.44 MB of room; the owner chose to strip it (Question 26), and Phase F's code added about 0.27 MB after that.
- **Owner's yes at the exit:** **given 2026-11-15 ("Yes, close F"). Phase F is closed.** F6 stays open (Question 34) and is carried forward. The exit test is now met: the owner rated the F11 samples **5 of 5 in Hindi and 5 of 5 in Marathi** for voice and captions (Question 36, 2026-11-15). F6 still waits for the owner's reading of the local scripts (Question 34). That is not part of the exit test, but it is an open task.

## Exit test (`docs/plan/MASTER-PLAN.md`, Phase F)

> Native readers rate Hindi at least 4 and Marathi at least 3.5 for voice and captions; a local voice and a local recogniser each complete a run through the sidecar protocol. Roadmap addition: one full video made with no cloud call (F9).

| Part | Status | Evidence |
|---|---|---|
| Hindi ≥ 4 and Marathi ≥ 3.5, voice and captions | **Met: Hindi 5, Marathi 5** (the owner, 2026-11-15; one number for voice and captions together) | F11 samples `samples/real-run/f11/hindi.mp4`, `marathi.mp4` (git-ignored), made with the local voice, local word timings and Devanagari captions at the calibrated speed. Every automatic check passed (Hindi 38.3 s, Marathi 40.5 s). Earlier, on six short lines, the owner rated the local voice 4 of 5 in both languages (F2b), against 2 of 5 for the cloud voices in A8. Only one reader (the owner) has rated anything. The F11 scripts are the example scripts, not A8's, which were not kept |
| A local voice completes a run through the sidecar protocol | **Met** | `parler-indic` (Indic Parler-TTS), in F4, F9 and F11: whole Hindi and Marathi videos, every check passed. Ignored-by-default test `crates/studio-cli/tests/parler.rs` runs the real model and passed by hand |
| A local recogniser completes a run through the sidecar protocol | **Met** | `whisper-small` (whisper.cpp), in F3 (English, own recordings), F4, F9 and F11. Two real outputs are saved as fixtures (`crates/studio-sidecar/tests/whisper.rs`), and one ignored test runs the real program and passed by hand |
| One full video with no cloud call | **Met, with placeholder pictures** | F9: Hindi and Marathi, local text, local voice, local recogniser, no music, `--offline`, run under macOS's sandbox with every network connection denied. Golden case `F9` does the same with stand-in sidecars. The pictures were plain colours: real pictures without the cloud are your own (`--pictures`), because F7 was cut |

## What Phase F delivered

| Task | Outcome | Commit |
|---|---|---|
| **F0** Task list | Approved by the owner | `c5b11f4` |
| **F1a** Sidecar protocol | `studio-sidecar`: JSON lines, the studio's limits, whole process group killed, stand-in sidecar | `3647da5` |
| **F1b** Sidecars in the commands | `--voice-provider`, `--recogniser`, remembered; `studio doctor`; golden case `F1` | `8bb9994` |
| (Question 26) Release size | The release program is stripped; `GS10` checks the 25 MB limit | `227c639` |
| **F8** Model registry | `data/models.toml`, `studio models list\|check`, unlisted models refused unless the person allows | `6f3bfd7` |
| **F2a** Your own recordings | `--voices FOLDER` | `dc86f4b` |
| **F3** Local recogniser | whisper.cpp and the small model as a sidecar, measured | `9d147da` |
| **F2b** Local Indic voice | Indic Parler-TTS as a Python sidecar; owner's rating 4 of 5 in both languages | `77488e8`, `99070c6` |
| **F10** Reading speed per script | Devanagari at 15 letters a second, chosen by the owner | `1041bf6` |
| **F4** Hinglish captions | `--captions hinglish`, rules in data, per-project spellings; owner confirmed the spellings | `f6cf6d0` to `9536c84` |
| **F5** Moj and ShareChat presets | From the platforms' own pages; ShareChat's 50 MB checked; unpublished values say so | `48280d9` |
| **F6** Local text | Qwen3-8B with `llama-server`; script prompt asks for the brief's language; **invents facts** | `bb3bdba` (waits for Question 34) |
| **F9** No cloud call | `--offline`, proved under a network-denying sandbox; golden case `F9` | `1458a0b` to `4d7a027` |
| **F7** Local pictures | **Cut by the owner** ("Skip F7") | `6c4a03a` |
| **F11** Samples | Rated by the owner: Hindi 5 of 5, Marathi 5 of 5 (Question 36) | `9d9c3bd` |
| **F12** This record | and the documents below | this commit |

## Phase F documents (`docs/plan/DOCS-PLAN.md`)

| Document | Where |
|---|---|
| Hindi and Marathi tutorial | `docs/guide/hindi-marathi.md` |
| Local-model how-to | `docs/guide/local-models.md` (with `docs/guide/local-text.md` from F6) |
| Sidecar guide | `docs/dev/sidecar-protocol.md`: the protocol, the two real sidecars, "Adding a sidecar" |
| Model registry | `docs/guide/models.md` |
| Threat model update | `docs/process/threat-model.md`, T9 (a hostile sidecar, a hostile model file) and open item 7 |
| Risk register review | `docs/process/risk-register.md`: R1, R2 and R6 updated; R15 to R19 added |
| Reading-speed method | `docs/phases/f10-reading-speed.md` |
| Changelog | `CHANGELOG.md` |

## Measured in this phase (Apple M4, 16 GB)

| What | Result |
|---|---|
| Local voice, Indic Parler-TTS | 3.9 GB of memory at the peak; 40 s of speech in 113 s |
| Local recogniser, whisper small | 0.9 GB; 1 to 2 s for 18 s of speech (10 s the first time); English 37 of 37 words right; Hindi and Marathi misspelt |
| Local text, Qwen3-8B Q4_K_M | about 6 GB; research and a four-scene script in 30 s (English), 60 s (Hindi), 148 s (Marathi) |
| Whole Hindi video, all local | 38.3 s of video in 144 s (F11) |

## Not verified

- **Any reader other than the owner** (Question 25). Every quality judgement in this phase, including the F11 rating, is one person's. The plan says "native readers", and one reader has rated.
- Whether the local voice reads numbers and dates correctly, line by line. The F2b rating covered the whole set.
- Hindi and Marathi recognition accuracy against a known script (no word error rate was computed; the A8 scripts were not kept). The larger whisper model was not tried.
- Marathi in Roman letters (the Hinglish rules were written for Hindi).
- A sidecar's real memory use (declared, not measured), and any sidecar run inside a sandbox of its own.
- Moj's and ShareChat's real upload checks (no account was made), and their safe areas (not published).
- Real pictures in an offline video.
- The script step of F9 was not run under the sandbox (it reaches the text server on `127.0.0.1`). It called no cloud service.

## For the owner

1. (Done: Phase F closed, 2026-11-15.) F6 (Question 34) stays open past the close.
2. **Read the local Hindi and Marathi scripts** (Question 34) so F6 can be closed.
3. **A second native reader**, if you have one (Question 25): one more rating of the F11 samples would make the result less one person's.
4. **Your Hugging Face token** has write permission. A read-only one is enough for the studio, and safer (threat model T9).
5. Order after this: **Phase D** (footage and clipping), then E, J, G, H. Phase D's first task is a detailed task list for you to approve.
