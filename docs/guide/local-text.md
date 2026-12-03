# Research and scripts from a model on this computer

`--text-provider local` sends research and the script to a text server on this computer instead of
Gemini: free, and nothing about the video leaves the machine for that step. Pictures, voices and
music still come from wherever they usually come from (add `--stand-in`, `--pictures`, `--voices`,
`--voice-provider` or `--recogniser` to change those).

**Status (2026-11-15, task F6):** tried for real with Qwen3-8B on an Apple M4 with 16 GB of memory,
in English, Hindi and Marathi. It works; see "What to expect" before trusting what it writes.

## Setting it up once

1. The server: `llama-server` from llama.cpp (MIT). On this Mac it is already installed (it came
   with whisper.cpp); otherwise `brew install llama.cpp`.
2. The model: `Qwen3-8B-Q4_K_M.gguf` (Apache-2.0, 5.0 GB) from
   https://huggingface.co/Qwen/Qwen3-8B-GGUF, in `~/Library/Application Support/TopSlate/models/`.
   `topslate models check FILE` says whether the file is the registered one.

## Each time

Start the server in a Terminal and leave it running (it takes about 6 GB of memory):

    llama-server -m "$HOME/Library/Application Support/TopSlate/models/Qwen3-8B-Q4_K_M.gguf" --alias qwen3-8b --port 11434 --host 127.0.0.1 -c 16384 --reasoning-budget 0

`--alias qwen3-8b` is the name the `local` profile in `data/providers/openai-compatible.toml` asks
for; `--port 11434` is the address it uses; `--reasoning-budget 0` turns off the model's "thinking"
step, which is slow and not needed for a script. Then, in another Terminal:

    topslate research my-video.topslate --text-provider local

Stop the server with Ctrl-C when you are done.

## With no cloud at all

`--offline` makes sure nothing goes to the cloud: with it, a step that would use the cloud stops the
command before anything is made and says what to use instead. A whole video with no cloud call
(measured 2026-11-15, Hindi, 32.5 s of video in about two minutes):

    topslate research my-video.topslate --offline --text-provider local
    topslate run my-video.topslate --offline --pictures my-pictures --voice-provider parler-indic --recogniser whisper-small --no-music

## What to expect (measured 2026-11-15)

- **Speed:** research and a four-scene script took 30 s in English, 60 s in Hindi and 148 s in
  Marathi.
- **Language:** the script is written in the language of the brief (title, topic and argument).
  Before this was put into the prompt (version 2 of `storyboard`), a Hindi brief got an English
  script.
- **Facts:** a local model cannot search the web, so every research statement is marked as
  unsourced, and the program says so. **It also invents things:** a figure that looks too exact
  ("a 2,000 sq ft roof collects 13,000 gallons in one storm"), costs in dollars for an Indian
  audience, and, in Marathi, a citation that was never in the research ("IPCC's 2023 report") and a
  made-up example. Read every figure and every named source before using a script.
- **Hindi and Marathi:** readable, with mistakes of grammar and word choice (for example "बरसात का
  पानी की आवश्यकता" for "बरसात के पानी की आवश्यकता"). A native reader should go over it.
