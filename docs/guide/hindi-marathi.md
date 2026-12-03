# Your first Hindi or Marathi video

A tutorial: from a Hindi (or Marathi) script to a finished video, with a voice and captions made on
your own computer. Nothing is spent, and nothing about the video goes to the cloud.

**Status (2026-11-15, Phase F).** Every command below was run on an Apple M4 with 16 GB of memory.
The owner rated the local voice 4 of 5 in Hindi and in Marathi on six short lines (F2b). The whole
sample videos of F11, made with the command below, were rated 5 of 5 in both languages by the
owner. The pictures in these examples are
placeholders. Use your own pictures (`--pictures`) for a real video.

## What you need, once

1. **The `topslate` program**, with `TOPSLATE_FFMPEG_DIR` set as the README says.
2. **The local voice**, Indic Parler-TTS (Apache-2.0). It needs a Python environment (1.1 GB) and the
   model (3.75 GB). You also need a Hugging Face account that has accepted the model's conditions.
   Follow `tools/parler/README.md`.
3. **The local recogniser**, whisper.cpp with its small model (MIT, 488 MB). It listens to the voice
   and finds when each word is said, so the captions appear on time:
   `brew install whisper-cpp`, then put `ggml-small.bin` in
   `~/Library/Application Support/TopSlate/models/`.
4. Check: `topslate doctor` starts each local model and says whether it works.
   `topslate models check FILE` says whether a model file is the one the program knows
   (see `docs/guide/models.md`).

Without step 2 or 3 you can still follow along. Use `--stand-in`, and the voice is a quiet tone and
the word timings are estimated from the script.

## 1. Start from a script

Copy the example and change its words:

    cp spec/examples/hindi-explainer.video.spec.md my-video.video.spec.md

(`marathi-explainer.video.spec.md` is the Marathi one.) Each scene has a `title`, `narration` (what
the voice says) and an optional `data_callout` (a short line shown on screen). Write numbers the
way you want them read. The voice reads digits, but how it reads a date or a large number was not
checked line by line.

Each scene's `duration_sec` is only a first guess. A scene lasts as long as its voice, plus a short
pause.

## 2. Make the video

    topslate run my-video.video.spec.md --offline --stand-in --voice-provider parler-indic --recogniser whisper-small --no-music

What each part does:

| Option | Why |
|---|---|
| `--offline` | No cloud service is called. If any step would still use one, the command stops before anything is made and says which |
| `--stand-in` | Placeholder pictures (plain frames). Replace with `--pictures FOLDER` for your own images |
| `--voice-provider parler-indic` | The local Hindi and Marathi voice (Divya for Hindi, Sunita for Marathi) |
| `--recogniser whisper-small` | Word timings heard on this computer |
| `--no-music` | There is no local music |

It takes a few minutes. Measured: a 38-second Hindi video took about 2.5 minutes, nearly all of it
the voice. The project folder `my-video.topslate` remembers the voice and recogniser, so a later
`topslate run my-video.topslate` or `topslate generate` uses them again (`default` goes back).

The finished videos are in `my-video.topslate/renders/`, one for each size (16:9 and 9:16 by
default), each with `.srt` and `.vtt` caption files beside it.

## 3. Check the captions

Captions are in Devanagari by default. They are timed so that 15 letters a second can be read
comfortably. The owner chose that speed (F10). A scene whose narration is too long for its time
gets a warning in `topslate status my-video.topslate`.

The voice check compares what the recogniser heard with the script. The small whisper model
**misspells** Hindi and Marathi words (for example लेत्यम for लिथियम), and Marathi slips into
Hindi words. So you will see differences listed. They are warnings only. The captions show **your
script's words**, not what was heard. The recogniser is used only for timing.

## 4. Hindi captions in Roman letters (Hinglish)

Many viewers read Hindi in Roman letters:

    topslate render my-video.topslate --captions hinglish

The voice stays Hindi. Captions, SRT and VTT are written the everyday way ("barish ka pani"). English
words are kept as written. The choice is remembered, and `--captions script` goes back. To fix a
word's spelling, put a `hinglish.toml` in the project folder:

    [words]
    "पहले" = "pehle"

The rules were written for Hindi. Marathi is romanized by the same rules and was not checked.

## 5. For Moj and ShareChat

    topslate render my-video.topslate --preset moj-vertical --preset sharechat-vertical

Both are 1080×1920. ShareChat's 50 MB limit is checked on the finished file. Neither platform
publishes the screen areas its buttons cover, so the usual vertical safe area is used.

## Research and the script from a local model too

`topslate research my-video.topslate --offline --text-provider local` writes research and a script
with a text model on this computer (see `docs/guide/local-text.md`). **Read it carefully.** In
Hindi and Marathi it makes grammar mistakes, and it invents figures and even sources (F6).

## What this does not do yet

- Real pictures without the cloud: use your own (`--pictures`). Local picture generation (F7) was
  cut.
- Music without the cloud.
- A second native reader's opinion. The ratings so far are the owner's alone.
- Other Indian languages. Their fonts are bundled but not checked by a native reader.
