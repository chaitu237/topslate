# TopSlate

> **Early and unreleased.** Nothing is tagged yet. This page is written from what runs today; the
> commands below were run on 2026-11-14 and their output is pasted.

Turn a written script into finished videos, one scene at a time, with the price shown before any
money is spent. Change one line of the script and only that scene is made again.

## First video, free

A script is a plain text file (copy `spec/examples/explainer-english.video.spec.md` to try). Check it, see what it would cost, then make two videos from it with
free stand-in pictures and tones (`--stand-in`: nothing is called, nothing is spent):

```bash
topslate spec check explainer-english.video.spec.md
topslate run explainer-english.video.spec.md --stand-in --preset draft-360
```

```text
explainer-english.video.spec.md: ok. "How a heat pump works", 4 scenes, about 28.5 seconds, format 1.0.0.
The script is not approved yet.
...
Made 13 things, reused 0, spent $0.00.
explainer-english.topslate/renders/explainer-english.draft-360.mp4
  39.0 s · 935 frames · 7.5× real time
  ok  streams: video h264, audio aac
  ok  picture size: 640×360, expected 640×360
  ok  length: 935 frames (935 expected), 38958 ms
  ok  loudness: -14.0 LUFS (target -14), true peak -12.0 dBTP (ceiling -1.0)
```

The video, its captions (`.srt`, `.vtt`) and the project are written beside the script. Five example
scripts, two of them Hindi and Marathi, are in [`spec/examples/`](spec/examples/).

## What it costs

Before a real run, ask:

```bash
topslate estimate explainer-english.topslate --stand-in=priced
```

```text
4 × image = $0.2016
4 × speech = $0.0120
4 × transcribe = $0.02
1 × music = $0.08
total: about $0.3136
```

With the real provider (Gemini, with your own key from `topslate key set gemini`), the same command
without `--stand-in` shows the price and `topslate generate` stops until you add `--approve DOLLARS`.
A project may spend at most $2.00 and a day $5.00 unless you raise those limits. Three real runs of the
12-scene sample billed exactly what was estimated, `$0.7808` each. All prices, and the free routes
(your own pictures, a text server on your own computer), are on
[What things cost](docs/guide/what-things-cost.md).

## Install

There is no installer yet. From a clone, on an Apple-silicon Mac:

```bash
git clone https://github.com/chaitu237/topslate.git
cd topslate
bash tools/ffmpeg/build.sh          # builds the media helper from source; downloads the FFmpeg source archive
export TOPSLATE_FFMPEG_DIR="$PWD/tools/ffmpeg/out/bin"
cargo build --release               # the Rust version is pinned in rust-toolchain.toml
target/release/topslate doctor
```

## Talk to an assistant about a project

```bash
topslate chat my-video.topslate --with openai-compatible --profile local   # a model on your own computer
topslate chat my-video.topslate --with anthropic                            # needs: topslate key set anthropic
```

It says what it plans before it acts, never spends without showing you the price and waiting for your
"yes", and records the whole conversation in the project's `logs` folder (`--resume latest` goes on
from it). No live model has been tried yet.

## Use it from an AI agent

`topslate mcp --root FOLDER` serves TopSlate to an agent over MCP with ten tools. The agent reaches
only the folders you give it, can approve at most `--max-approve` dollars in one call (default
`$1.00`), and has no tool that deletes, changes a limit or reads the key. Read the
[threat model](docs/process/threat-model.md) first: it says what that does not stop. Instructions for
agents are in [`skill/`](skill/).

## Learn more

- [Command reference](docs/guide/commands.md) (generated from the program)
- [The spec file format](spec/SPEC.md), with a [JSON Schema](spec/video.spec.schema.json)
- [Architecture](docs/dev/ARCHITECTURE.md), [decision records](docs/adr/), [adding a provider](docs/dev/adding-a-provider.md)
- [Benchmark results](bench/RESULTS.md)
- [Changelog](CHANGELOG.md), [plan and ledger](docs/plan/PROGRESS.md)

## What it does not do

- The desktop app is being built (Phase E) and is not packaged: from a clone, build and start it with
  `cargo run --release -p topslate-app --features window`. The command line is the finished part.
- It runs on macOS on Apple silicon only, and needs the media helper built first.
- It does not publish anywhere. `target_platforms` in a script is recorded and nothing more.
- Hindi and Marathi voices from the provider were listened to and rated 2 of 5 (2026-11-13). Scripts in
  those languages work, and the voices are not good enough to publish without a person judging them.
- Research from a provider without web search (a local text server) has no sources.
- It is not audited. Read the threat model before giving an agent access.

## Licence

Code under Apache-2.0 ([`LICENSE`](LICENSE), [`NOTICE`](NOTICE)); contributions are signed off
([`CONTRIBUTING.md`](CONTRIBUTING.md)). Security problems: see [`SECURITY.md`](SECURITY.md).
