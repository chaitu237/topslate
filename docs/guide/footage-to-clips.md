# From your own footage to five clips

This guide takes a long video of yourself talking and makes short 9:16 clips from it, with
captions. Everything here runs on your computer. The steps that call a paid service say so and
stop to ask first.

**Status (2026-11-17, task D10).** The whole way was run on a real 38-minute Marathi talk (640×360):
heard, laid out, five moments, five 9:16 clips with captions, each passing the output checks, and the
OTIO of the edit. **Not yet done:** opening the OTIO in DaVinci Resolve and Kdenlive (yours to do),
and choosing the moments with a model on a talk this long (see step 5). Where a step has a limit you
may meet on a long talk, it is said below.

## What you need

- A video as MP4 or MOV, in H.264, HEVC or ProRes (WebM and MKV are not read).
- For hearing the words on this computer: the recogniser in `docs/guide/local-models.md`.
- For choosing the best moments: a text model. Either a paid one (the command shows the price and
  waits for `--approve`), the free local one in `docs/guide/local-text.md`, or `--stand-in`, which
  picks evenly spaced moments and spends nothing (good for trying the steps).

## 1. Make a project and bring the video in

    topslate new talk.topslate --title "My talk"
    topslate import talk.topslate ~/Movies/my-talk.mp4
    topslate assets talk.topslate

`import` checks the file before it copies it, and tells you what it found (size, frame rate, sound
tracks). A file that is not a video, is too large (over 20 GB), or is in a format the program does
not read is refused with the reason. If the picture is larger than 1080p, has uneven frames (common
on phones) or is ProRes, a small steady copy is made for previews; the render still reads the
original. The disk must have room for the copy and its proxy; if not, nothing is imported.

## 2. Say which part of the video is a scene

A scene is a clip of the video, written in the project's spec file (`video.spec.md`). `topslate assets`
gives the name to use. A scene is at most 10 minutes and at least 1.2 seconds, so **a talk longer
than 10 minutes needs several scenes** that follow one another:

```yaml
- id: part_1
  title: Part 1
  duration_sec: 600.0
  camera_rig: default
  opuscar_style: documentary_evidence
  narration: ""
  data_callout: null
  footage:
    file: my-talk.mp4
    in: 0
    out: 600
```

`duration_sec` must equal `out` minus `in`. The format is in `spec/SPEC.md`. (This hand-writing is
the roughest step; a command to lay a whole video out in scenes does not exist yet.)

## 3. Hear the words

    topslate transcribe talk.topslate --language en
    topslate transcript talk.topslate

`transcribe` uses the local recogniser by default and costs nothing; it hears the video in pieces of
about two minutes, each ending at a quiet moment. The 38-minute talk took 14 minutes (a development
build, one 16 GB Mac) and gave 3,870 words. `--language` takes
`en`, `hi` or `mr`; left out, the recogniser decides. `transcript` lists the words with numbers and
times. Hindi and Marathi spellings from the small model are rough (R18 in the risk register): they
are used for timing, and for captions only after you have read them.

## 4. Tidy it (optional)

    topslate cut talk.topslate --pauses-over 1.5 --fillers
    topslate cut talk.topslate --words 120-145
    topslate undo talk.topslate

`cut` removes long pauses, filler words ("um", and Hindi fillers that stand alone; the lists are in
`data/fillers.toml`) and words you choose by number. A cut never clips a word. All you ask for in
one command is one edit, so one `undo` takes it back. Smaller changes are `topslate edit`: `split`,
`trim`, `roll`, `slip`, `delete` and `move`, with times in seconds (`2.5`) or frames (`48f`).

## 5. Choose the best moments

    topslate highlights talk.topslate --count 5 --seconds 30-60 --stand-in

Without `--stand-in` the command shows the price and stops until you give `--approve DOLLARS`. The
answer is checked: each moment is inside the transcript, within the length you gave, and no two
share words. A moment that starts or ends in the middle of a sentence is moved to the nearest
sentence, and the move is said. If the talk has so few sentence marks that moving would break the
length (the local recogniser writes few for Marathi: about one a minute), the moment keeps the words
it was given and says so.

`--stand-in` picks five evenly spaced moments: it spends nothing and does not choose by content.

**A model cannot choose on a long talk here.** The whole transcript goes to the model in one request.
The 38-minute Marathi transcript is about 62,000 tokens (Devanagari takes many), and the local model
(`docs/guide/local-text.md`) on a 16 GB Mac takes 16,384, so `--offline --text-provider local` stops
with "exceeds the available context size". A paid model with a long window may take it (not tried).
Choosing in windows is not built yet.

## 6. Make the clips

    topslate clips talk.topslate

This makes one 9:16 project for each moment, with the footage and its words as captions, in a
folder beside the project (here `talk-clips`, holding `01.topslate`, `02.topslate` and so on).
**Each clip's project holds its own full copy of the video**: five clips from this 85 MB talk took
406 MB; from a 3 GB video they would take 15 GB. Check the free disk first. For a
wide video the 9:16 frame is a window that follows a rough estimate of the subject (where the
picture moves and has detail; no model, so it can be pulled by a busy background). To place it
yourself, pin it in the spec with `reframe` (`spec/SPEC.md`).

## 7. Write the videos

    topslate render talk-clips/01.topslate --preset vertical-1080

The finished file, with `.srt` and `.vtt` caption files, is written in the project's `renders`
folder, and checked (size, length, sound level) before it is given its name.

For a clip of footage that is already the export's size and frame rate, `--copy` copies the picture
instead of drawing it again; see `docs/guide/export-for-platforms.md`.

## If something goes wrong

- *"not imported: it needs about N MB"* — free disk space and import again.
- *A word is cut in half* — it should not be; `cut` never clips a word. Tell us, with `undo` first.
- *The window follows the wrong thing* — pin it with `reframe`.
- Any command's own message says what it did and did not do; `topslate doctor` checks the helper and
  the local models.
