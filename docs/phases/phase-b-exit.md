# Phase B (Speed): exit check and performance report

- **Date:** 2026-11-13
- **Branch:** `main` (local only; nothing pushed)
- **Real spend in Phases A to C so far:** `$2.4000` of `$10.00` (B1 `$0.7808`, B2 `$0.7808`, final run `$0.7808` + `$0.0584`)
- **Gate:** `scripts/check.sh` (312 Rust tests, 1 ignored, plus 12 harness tests) and `scripts/golden.sh` (15 cases, including the new `G8`) pass.
- **Owner's yes at the exit:** **given 2026-11-13, with the targets restated** (see "Closed" below). Phase B is closed.

## Exit test (`docs/plan/MASTER-PLAN.md`, Phase B)

| Part | Status | Evidence |
|---|---|---|
| A full 12-scene build in 110 s or less, on one approved real run | **Met at B2 (67.8 s); not met in the final run (125.9 s)** | Three real runs: 137.7 s (B1), 67.8 s (B2), 125.9 s (final, after B3 to B5). In the final run one transcription call was told to slow down twice (waits of 30 s and 59 s) and held the run open until 99.5 s, 37 s after the last picture; the pictures, voices and music were done by 62.8 s, and the render takes about 13 s, so without the provider's waits it would have been about 76 s. The spread is the provider's, not the scheduler's, but the target is missed on the latest run |
| A one-line edit in 26 s or less | **Not met: 27.9 s** (1.9 s over) | Real reword, `$0.0584`, 3 jobs remade and 34 reused. The picture call took 25.7 s of the 27.9 s; the re-render took about 2.2 s. The engine's own share is already small, so 26 s cannot be met while a narration edit remakes the picture (the 2026-11-12 run took 33.2 s) |
| Peak memory 400 MB or less | **Met for the render (317 MB); not met for the whole real run (433 MB)** | Render only, `bench/`: 317 MB (280 to 317), 5 runs, load 11. Whole `studio run` on the real provider, `/usr/bin/time -l`, the method `GS9` and the 2026-11-12 figure of 500 MB use: 433 MB, 8 percent over. Which of the two `GS9` means is for the owner to say |
| Identical output | **Not byte-identical; the picture and sound changed slightly, on purpose** | B3: decoded frames identical to the pieces' own (test). B4: picture differs by 1.0 level on average from the old converter (max 19; 0.003 percent of values over 8). B2b: a loud click is limited, which changes sound near it. The finished file passes all its own checks |
| Stand-in measurements meet the rest | **Met** | `bench/RESULTS.md` |
| `golden.sh` green | **Met** | 15 of 15; `G8` added |

## What Phase B delivered

| Task | Outcome | Commit |
|---|---|---|
| **B1** Baseline | One real run: 137.7 s, `$0.7808`, no "slow down" answers; music started at 87.6 s and finished last | ledger only |
| **B2** Scheduler | One gate per model: spacing, halve on "slow down", hold every call to that model, give the place back while waiting; music asked for first. Real run: **67.8 s** (target 110 s) | `b961246`, `75e6316` |
| **B2b** Loud click | A 10 ms click held the whole mix 3.8 dB under target and the finished video failed its own loudness check. A limiter turns down the click only; 1 dB of room under the ceiling for the encoder | `ec97043` |
| **B3** Segment cache | Each scene is drawn and encoded as its own piece and joined with the sound without encoding again. Re-render after one change: **2.8 s** at first, **2.3 s** now. Needed the media helper rebuilt with the `concat` reader | `42183af`, `ef78192`, `902a785` |
| **B4** Smaller frames | RGBA to planar YUV 4:2:0 (BT.709, limited) in Rust; frames sent 3.1 MB instead of 8.3 MB. Kernel time 8.4 to 8.6 s down to 6.1 to 6.4 s; wall time unchanged | `1f58ca7` |
| **B5** Buffers and memory | Buffer pools (no measured effect), a pre-sized picture buffer (peak down about 100 MB, reclaims down 20 percent), then a limit of **4 drawing threads** after a scaling test showed more threads only cost. Peak **317 MB**, page reclaims **428 thousand** (from 870 thousand) | `ad946a4`, `cfdf1a8`, `5162c39` |
| **B6** Benchmark harness | `bench/`: four tasks, JSON results, generated tables, recorded FilmCraft entries | `9af4144` |
| **B7** This record, golden case `G8` (a one-scene re-render must take at most 6 s: measured 1.9 s) | | this commit |

Also done in Phase B and not in the plan: the golden case `G5` now measures a cold render (owner approved); the quality gate runs the harness tests; sccache was tried and is documented as optional.

## Performance report

All on an Apple M4, 10 cores, 16 GB, macOS 26.6. Real pictures and voices from the B1 run, 1080p, 24 fps, 73.2 s, release build. Machine busy (load 9 to 11) during the latest runs: expect 10 to 30 percent of noise.

| | 2026-11-12 (before this plan) | After Phase B |
|---|---|---|
| Whole build, real provider | 217 s (3 min 37 s), 2 "slow down" waits | **67.8 s** (B2) and **125.9 s** (final, after B3 to B5): the provider's waits swing it by about 60 s |
| Cold render | 9.2 s | **12.6 s** (12.4 to 12.7), about 37 percent **slower** (B3 started a separate encoder for each scene) |
| Re-render after one change | 9 to 10 s (it drew every frame) | **2.3 s** (2.2 to 2.4) |
| Render with nothing changed | 8.9 s | **1.4 s** |
| Peak memory | 500 MB (whole program) | **317 MB** render only; **433 MB** whole real run |
| Page reclaims, cold render | 761 thousand (2026-11-12) | **428 thousand** |
| Cost of a build, estimate and bill | `$0.7808` | `$0.7808`, exact |
| One reworded line, real provider | 33.2 s | **27.9 s** (the picture call is 25.7 s of it) |

Source: `bench/RESULTS.md`, `docs/phases/measurements-2026-11-12.md`, and the ledger.

What decided the numbers:

- **Provider waiting dominated the build.** Fixing the order (music first) and the pacing took 70 s off.
- **The encoder, not the drawing, sets render speed.** Past 4 drawing threads the render gets no faster and uses more processor time and memory (`data/render.toml`).
- **Drawing the picture with the camera move is the biggest processor cost** (6 times the YUV conversion, by `sample`). Nothing in the plan addresses it yet.
- **Memory was mostly allocator waste**: a picture read into a buffer that grew by doubling, and too many frames in flight.

## Rulings and notes carried forward

1. **The cold render is slower than before Phase B**, in exchange for fast edits. If first-render speed matters more, draw the next scene while the last one encodes (not tried).
2. **Frames a second means something only for cold renders**; the harness drops it elsewhere.
3. **The limit of 4 drawing threads is from one Mac and one project.** It is a number in `data/render.toml`.
4. **Output is no longer byte-identical to Phase 1**, for the reasons in the exit-test table.

## Not verified

- Anything on a quiet machine for the render numbers: the latest `bench/` runs had a load of 9 to 11 (the real runs had 2.7).
- A vertical preset, a 4K render, a project over 10 minutes (`ten-minutes.video.spec.md` exists and was not used), another machine.
- Nobody has listened to the video made after the loudness fix, around 0:17.
- Whether the provider's "slow down" waits on transcription repeat: they appeared in 4 of the 5 real builds so far (twice on 2026-11-12, none at B1, two at B2 that did not matter, two at the final run that did).

## Closed (2026-11-13)

The final real run missed the full-build (125.9 s against 110 s) and one-line-edit (27.9 s against 26 s) targets, for reasons the engine does not control. The owner chose to **restate the targets as what the engine controls and close Phase B**:

| Restated target | Measured | Status |
|---|---|---|
| Cold render of the real 12-scene sample, at most 15 s (replaces `GS8`'s 170 frames a second) | 12.6 s (12.4 to 12.7) | Met |
| Re-render after one scene changes, at most 3 s | 2.3 s (2.2 to 2.4); `G8` 1.9 s | Met |
| Peak render memory, at most 400 MB | 317 MB (280 to 317) | Met |
| Real-provider times | reported, not promised: build 67.8 s and 125.9 s, edit 27.9 s | Reported |

Two things this closing gives up, written down so they are not forgotten: the cold render is slower than before Phase B (12.6 s against 9.2 s) in exchange for fast edits, and `GS8`'s 170 frames a second is no longer the bar.

Proposals, not tasks (need the owner's yes, recorded as Question 18 in the ledger):

1. **Stop one slow transcription from holding the run.** When a call is told to wait longer than a set time, use estimated word timings for that scene and say so. Would have made the final run about 76 s. Suggested as the first pipeline task of the next phase that touches `generate`.
2. **Keep the picture when only the narration changes**, if the picture prompt does not depend on it. Would take a reword to about 5 s. A product decision.
