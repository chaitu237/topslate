# How to use local models

A how-to guide. Each step of a video can be done on your own computer instead of by a cloud
service. It is free, and nothing about that step leaves the machine. This page says which steps can,
what each needs, and what it costs in memory and time. Measured on an Apple M4 with 16 GB of memory,
2026-11-15.

| Step | Local way | Needs | Memory | Time | Quality, as far as measured |
|---|---|---|---|---|---|
| Research and script | `--text-provider local` | `llama-server` and Qwen3-8B (5.0 GB) | about 6 GB | 30 s (English) to 148 s (Marathi) for four scenes | Works. In Hindi and Marathi it makes mistakes and **invents figures and sources**. See `local-text.md` |
| Pictures | `--pictures FOLDER` (your own) | your images | none | seconds | Yours. Local picture generation (F7) was cut |
| Voice | `--voice-provider parler-indic` | Python environment (1.1 GB) and Indic Parler-TTS (3.75 GB, gated) | 3.9 GB | about 3 s of work for each second of speech | Owner's rating 4 of 5 in Hindi and Marathi (six lines) |
| Voice, your own | `--voices FOLDER` | your recordings | none | seconds | Yours |
| Word timings | `--recogniser whisper-small` | `whisper-cli` and `ggml-small.bin` (488 MB) | 0.9 GB | 1 to 2 s for 18 s of speech (10 s the first time) | Timing good. Hindi and Marathi words misspelt, so it is used for timing only |
| Music | `--no-music` | nothing | none | none | No local music exists |

## Set each one up

- **Text:** `docs/guide/local-text.md` (install, start the server, stop it).
- **Voice:** `tools/parler/README.md`. You sign in to Hugging Face and download the model yourself.
  The program never asks for your token and never downloads a model.
- **Word timings:** `brew install whisper-cpp`, and `ggml-small.bin` from
  https://huggingface.co/ggerganov/whisper.cpp into `~/Library/Application Support/TopSlate/models/`.
- **Check:** `topslate doctor` starts each local voice and recogniser and says whether it works.
  `topslate models list` shows the models the program knows, with their licences.
  `topslate models check FILE` says whether your file is one of them (`docs/guide/models.md`).

The voice and the recogniser stay loaded only while a command runs. The text server runs until you
stop it.

## Use them

Choose per step, and mix with cloud steps if you like:

    topslate run my-video.video.spec.md --voice-provider parler-indic --recogniser whisper-small

The choices of voice and recogniser are remembered by the project. `--voice-provider default` and
`--recogniser default` go back to the cloud provider's. Work made by a local model is kept apart from
the provider's. Changing back makes that step again. It does not reuse the other's work.

## Use nothing but local models

    topslate research my-video.topslate --offline --text-provider local
    topslate run my-video.topslate --offline --pictures my-pictures --voice-provider parler-indic --recogniser whisper-small --no-music

`--offline` stops the command before anything is made if any step would still call the cloud, and
says which step and what to use instead. A text server must be on this computer (`localhost`,
`127.0.0.1` or `[::1]`). This was tested with macOS's sandbox denying every network connection, and
a Hindi and a Marathi video were made that way (F9).

## A model the program does not know

A local voice or recogniser says which model file it uses, with the file's SHA-256. If that file is
not in the registry, the program refuses it, because its licence is not known. If you have checked
the licence yourself, `--allow-unlisted-model` allows it for one run. It is not remembered, and an
assistant's tools cannot pass it.

## Things to know

- **Disk and memory:** the three models and the Python environment take about 10 GB of disk. The
  voice (3.9 GB) and the text server (about 6 GB) together leave little room on a 16 GB Mac. Stop
  the text server before making voices if the machine is slow.
- **Python:** the voice runs in Python, outside the program. If the environment is broken or
  missing, the voice answers every request with what to install. The exact package list is in
  `tools/parler/requirements.lock`.
- **Nothing is downloaded while a video is made:** the voice runs with Hugging Face's offline switch
  on.
