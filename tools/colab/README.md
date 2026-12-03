# Development tests on a free Colab GPU

Each script in `tests/` tries one capability on a free Colab T4 and prints one line,
`RESULT {json}`, with what it measured. `run.py` drives it through Google's Colab CLI and keeps the
result. Results so far: `docs/phases/colab-t4-2026-12-03.md`.

## Rules (from Colab's own FAQ, and the owner's rulings in the ledger, Question 65)

- One Google account. Never a second account to get more free time.
- Code runs through `colab exec` (the notebook kernel). No `colab ssh`, no tunnels, no servers.
- No voice cloning or lip-sync of real people on Colab.
- Licences were set aside for these development tests; before anything ships, each model's licence is read.

## Use

```bash
uv tool install google-colab-cli          # once; then sign in when it asks (choose the project's account)
python3 tools/colab/run.py whisper         # or: wan_t2v sdxl qwen_script indictrans2 ltx_video nvenc musicgen polish word_timings
~/.local/bin/colab stop -s topslate        # when done: releases the GPU
```

`run.py` starts a T4 machine named `topslate` if none is running, installs what the script's
`# needs:` line names, uploads its `# inputs:`, runs it, downloads its `# outputs:` to
`samples/real-run/colab/TEST/` and appends the result to `samples/real-run/colab/results.jsonl`
(both outside git).

## Inputs

Made on the Mac with the project's own media helper, into `samples/real-run/colab/inputs/`:

```bash
F=tools/ffmpeg/out/bin/ffmpeg
$F -ss 600 -t 60 -i "$HOME/Library/Application Support/TopSlate/test-footage/marathi-talk-0aAKe6Wajvg.mp4" -vn -ac 1 -ar 16000 -c:a pcm_s16le samples/real-run/colab/inputs/marathi-talk-60s.wav
$F -i samples/real-run/f11/hindi.mp4 -vn -ac 1 -ar 16000 -c:a pcm_s16le samples/real-run/colab/inputs/hindi-voice.wav
cp samples/real-run/colab/sdxl/sdxl-base.png samples/real-run/colab/inputs/   # made by the sdxl test
```

## What the machine is

Free tier, 2026-12-03: a Tesla T4 with 15 GB, 2 processor cores, 13 GB of memory, 121 GB of disk.
Large text encoders (UMT5-XXL, T5-XXL) do not fit beside the rest in 13 GB, so the video tests run
them alone on the GPU first and pass the embeddings on.
