# Phase 1 — measurements

- **Date:** 2026-11-12
- **Machine:** Apple M4, 16 GB, macOS 26.6 (the baseline machine of the design, section 8)
- **How:** `bash scripts/measure-long.sh` builds the release tool, runs `studio run <100-scene spec> --stand-in` into a scratch folder, samples the combined resident memory of the tool and its helper processes every half second, and compares with the design's targets. Stand-in providers make real pictures and tones, so rendering, mixing, encoding and every check run for real; only the AI calls are replaced.
- **Sample:** `samples/ten-minutes.video.spec.md`, made by `tools/samples/make_long_spec.py`: 100 scenes, filler narration of about 15 words each, a callout on every fifth scene, four camera moves in rotation.

## Result: ten minutes (100 scenes)

| Measure | Target (design) | Measured |
|---|---|---|
| Length produced | about 10 min | 615.8 s (scene lengths follow the stand-in voice) |
| Peak memory, tool plus helpers | under 1.5 GB (8.1) | **887 MB** |
| 1080p landscape export | faster than real time (8.6) | **8.3×** real time |
| 1080p vertical export | faster than real time | **8.4×** real time |
| Export checks (streams, size, length, loudness) | all pass | both pass |
| Whole run, estimate to second file | — | 158 s |
| Jobs | — | 301 made (100 pictures, 100 voices, 100 timings, 1 music) |

## Also measured: fifteen minutes

A first run with wordier filler gave 924 s of video (the 100 scenes lasted about 9 s each): peak memory **597 MB**, 8.0× and 8.4× real time, both checks passed. Memory varies from run to run (here 597 and 887 MB) because how many decoded pictures sit in the 512 MB picture cache at the moment of sampling differs; both are far inside the limit.

## What this does and does not show

- It shows that memory stays flat for a long video: it is bounded by the picture cache (512 MB), a bounded queue of frames in flight, and the streamed sound mix, not by the length of the video. A 15-minute run used no more than a 10-minute one.
- It does **not** measure the design's other memory targets: idle under 300 MB and editing a 10-minute project under 1 GB need the desktop app (phase 2).
- Speed was measured with a still-picture compositor on a 10-core machine; a GPU compositor or heavier effects (phase 3) will change it.
- Stand-in pictures are 1280×720 gradients. Real 2K pictures from Gemini are about four times larger when decoded; the cache budget keeps memory flat, at the cost of re-decoding some pictures. The real video in Task 16 is short, so this is not yet exercised at scale.
