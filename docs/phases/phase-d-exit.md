# Phase D (Footage and clipping): exit record, **not closed**

- **Date written:** 2026-11-17. **Branch:** `main` (local only; nothing pushed).
- **State:** D1 to D9 are done. **D10 was run 2026-11-17 up to the editors:** five 9:16 captioned clips
  from the 38-minute Marathi talk, each passing the output checks, and the OTIO of the edit. **The
  OTIO has not been opened in Resolve or Kdenlive (the owner's step), so the exit test is not met and
  Phase D is not closed.** The five moments were evenly spaced (`--stand-in`), not chosen by a model:
  the local model cannot take a talk this long in one request (R25).
- **Gate (at D9):** `scripts/check.sh` passes (702 Rust tests in the run, 4 ignored; the harness tests
  too) and `scripts/golden.sh` passes (24 PASS lines), run 2026-11-17. `G5` 141 frames a second
  (limit 60), `G8` re-render 1.7 s (limit 6 s), `GS10` release program 22.40 MB (limit 25 MB).
- **Downloads in Phase D**, each with the owner's yes in the ledger: `yt-dlp` updated, and one
  CC BY Marathi talk (38 min, 84.7 MB) kept outside the repository (Questions 40 and 41). No paid
  service was called by the Phase D work recorded here (highlights and transcription were tried with
  stand-ins or on this computer); the running total is in the ledger.

## Exit test (`docs/plan/MASTER-PLAN.md`, Phase D)

> Five 9:16 clips with captions, each passing the output checks; the OTIO opens in both Resolve and
> Kdenlive with cuts within one frame and no relinking.

| Part | Status | Evidence |
|---|---|---|
| Five captioned 9:16 clips from a 30-minute talk, each passing the output checks | **Met, on a 38-minute talk, with evenly spaced moments** | `~/Library/Application Support/studio/d10/talk-clips/01..05.studioproj/renders/*.vertical-1080.mp4` (outside the repository: the talk is someone else's CC BY work). Each 1080×1920, h264/aac, length equal to the frames asked for (1438, 1104, 1418, 1385, 1427), loudness -14.2 to -14.4 LUFS, true peak under -1.9 dBTP; 44 to 58 MB each; `.srt` and `.vtt` beside each. A frame of clips 1 and 3 was looked at: the speaker is inside the window and the Devanagari captions are drawn and readable (the words are the small recogniser's rough spelling). Hearing took 14 min, each render 104 to 137 s (a development build) |
| The OTIO opens in DaVinci Resolve | **Not run** | `talk.otio` (four clips, 0 to 57,897 frames at 25 fps) and `clip01.otio` to `clip05.otio` were written and **checked by an independent script (structure, frame counts, EDL agreement, and each clip's sound lined up with the source at the in-point to within 20 ms)**; no editor has opened one |
| The OTIO opens in Kdenlive | **Not run** | Same |
| Cuts within one frame, no relinking | **Cuts: met in our reading** (record in and out are contiguous and equal the frames; a clip's start is within half a frame). **Relinking: not run** | The media reference is the project's own hash-named copy (no file ending), which an editor may not recognise (R20) |

## What Phase D delivered

| Task | Outcome | Commit |
|---|---|---|
| **D0** Task list | Approved by the owner | `4463d14` |
| **D1** Import | `studio import`, `studio assets`: checked before copied; proxies for 4K, uneven-rate and ProRes | `4471742` |
| **D2** A scene is a clip | Spec 1.1.0, `footage: { file, in, out }` | `469ecc5` |
| **D3** Render footage | Footage scenes drawn from the video's own frames and sound; golden case `D3` | `d1589cd` |
| **D4** Trim and cut | `studio edit` (split, trim, roll, slip, delete, move), `undo`, `redo`; agent tools | `66ef0b3` |
| **D5** Edit by transcript | `studio transcribe`, `transcript`, `cut` (words, pauses, fillers); the owner kept the Hindi filler list | `38c2229`, `741433d` |
| **D7** Highlights | `studio highlights`, `studio clips`; the answer is checked against a fixed schema | `2ef738f` |
| **D8** 9:16 reframing | A window that follows a built-in estimate; pins in the spec win | `5b449ba` |
| **D6**, **D6b** OTIO and EDL | `studio export-timeline --otio --edl`; made scenes written as rendered pieces | `e4c5272`, `f55b07d` |
| **D9** Copy without re-encoding | `studio render --copy`; 60 s of footage 2.5 s against 8.3 s (debug build) | `081e7ab` |
| **D10** Exit sample | **Run up to the editors**; highlights by stand-in; found and fixed two bugs (sparse sentence marks in highlights; clip start between frames in OTIO) | this record's commit |

## Known limits carried out of Phase D

- The local text model cannot choose moments on a talk longer than a few minutes of Devanagari (R25).
- `studio clips` copies the whole video into each clip's project (R26).
- A scene is at most 10 minutes, so a long talk is hand-written into several scenes (R23).
- The 9:16 window is a rough estimate, looked at on one talk (R22).
- The OTIO and EDL writers were made from memory of the formats; the format documents were not read
  (R20). The EDL has one video track and no captions.
- `--copy` was tried only on a video the helper's own encoder made (R21).
- Only Hindi fillers the owner kept, and English, are removed by `cut --fillers`; Marathi has no list.
- The recogniser's Hindi and Marathi spellings are rough (R18).

## Phase D documents (`docs/plan/DOCS-PLAN.md`)

| Document | Where |
|---|---|
| Footage tutorial, "From your own footage to five clips" | `docs/guide/footage-to-clips.md` |
| Platform export how-tos; hand off to an editor | `docs/guide/export-for-platforms.md` |
| Command reference | `docs/guide/commands.md` (generated) |
| Spec format for footage | `spec/SPEC.md` (a stale "rendering does not work yet" line was corrected) |
| Threat model update for imported footage | `docs/process/threat-model.md`, T5 |
| Risk register review | `docs/process/risk-register.md`: R20 to R24 added |

## What the owner must do to close Phase D

1. Open `d10/talk.otio` (and `clip01.otio`) in DaVinci Resolve and in Kdenlive and tell me what happened: cuts right, and whether it asks to relink.
2. Decide how highlights are chosen on a long talk (R25): built in windows, or a model with a long window.
3. Say yes here if the exit test is met.
