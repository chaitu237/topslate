<p align="center">
  <img src="assets/brand/banner.svg" alt="TopSlate: script in, finished video out, the price before any spend" width="100%">
</p>

<p align="center">
  <b>Turn a written script into a finished video, one scene at a time.<br>
  In your language. Every price is shown before anything is spent, and nothing is spent without your yes.</b>
</p>

<p align="center">
  <a href="https://github.com/chaitu237/topslate/actions/workflows/checks.yml"><img alt="Checks" src="https://github.com/chaitu237/topslate/actions/workflows/checks.yml/badge.svg"></a>
  <a href="LICENSE"><img alt="Licence: Apache-2.0" src="https://img.shields.io/badge/licence-Apache--2.0-7b7bff"></a>
  <img alt="Platform: macOS on Apple silicon" src="https://img.shields.io/badge/macOS-Apple%20silicon-1a1c26">
  <img alt="Written in Rust, no unsafe code" src="https://img.shields.io/badge/Rust-no%20unsafe-ffb454">
  <img alt="Multilingual: captions in 12 writing systems" src="https://img.shields.io/badge/multilingual-12%20writing%20systems-4ade80">
  <img alt="Status: early, unreleased" src="https://img.shields.io/badge/status-early%20%26%20unreleased-9a9db0">
  <a href="CONTRIBUTING.md"><img alt="Contributions welcome" src="https://img.shields.io/badge/PRs-welcome-7b7bff"></a>
</p>

<p align="center">
  <a href="#-try-it-in-two-minutes-free">Try it</a> ·
  <a href="#-what-makes-it-different">Why</a> ·
  <a href="#-what-it-can-do-today">Features</a> ·
  <a href="#-roadmap">Roadmap</a> ·
  <a href="docs/guide/commands.md">Commands</a> ·
  <a href="CONTRIBUTING.md">Contribute</a>
</p>

<p align="center">
  <img src="docs/media/demo-languages.gif" alt="Four scenes TopSlate made, with captions in English, Spanish, Hindi and Russian, each word lit as it is spoken" width="560"><br>
  <sub>English · Español · हिन्दी · Русский. Made by TopSlate with its free placeholder pictures and voices; with your own provider key the same scripts get real pictures and voices.</sub>
</p>

---

## ✨ What makes it different

Most AI video tools take your money first and show you what you got afterwards. TopSlate works the other way round.

| | |
|---|---|
| 💸 **The price comes first** | Every step is priced before it runs. Spending needs an amount you type, not a click on "yes". A project may spend at most **$2** and a day **$5** unless you raise those limits yourself. Three real runs of the 12-scene sample were billed exactly what was estimated: **$0.7808** each. |
| ♻️ **Change one line, pay for one scene** | The script is a plain text file. Edit one sentence and only that scene is made again; everything else is reused at no cost. |
| 🌍 **Multilingual from the first line** | Write the script in your language. Captions are shaped and lit word by word in **12 writing systems**: Latin (English, Spanish, French, German, Vietnamese…), Greek, Cyrillic and nine Indian scripts (Devanagari for Hindi and Marathi, Bengali, Tamil, Telugu, Gujarati, Kannada, Malayalam, Gurmukhi, Odia). Text no bundled font can draw (Arabic, Chinese and Japanese today) is stopped before the render, never shipped as empty boxes. |
| 🤖 **Your AI agent can drive it, safely** | `topslate mcp` gives an agent (Claude, Codex, Gemini and others) ten tools over MCP. It reaches only the folders you give it, can approve at most the amount you set, and has no tool that deletes, raises a limit or reads a key. |
| 🖥️ **Runs on your Mac** | One Rust program. Keys live in the macOS Keychain. Voices, word timings and the script writer can each run on your own computer for free. |
| 🔓 **Open source** | Apache-2.0. No account, no telemetry, no hidden network calls. |

## 🚀 Try it in two minutes, free

<p align="center">
  <img src="docs/media/terminal.svg" alt="A terminal: TopSlate says a video would cost $0.3136, waits for an approval of 0.32, then makes it and checks it" width="100%">
</p>
<p align="center"><sub>Real output, recorded with the priced placeholders: the prices are real figures, nothing was called and nothing was paid.</sub></p>

**You need:** a Mac with Apple silicon, [Rust](https://rustup.rs) and about 15 minutes for the first build.

```bash
git clone https://github.com/chaitu237/topslate.git
cd topslate
bash tools/ffmpeg/build.sh          # builds the media helper from source (downloads the FFmpeg source)
export TOPSLATE_FFMPEG_DIR="$PWD/tools/ffmpeg/out/bin"
cargo build --release               # the Rust version is pinned in rust-toolchain.toml
target/release/topslate doctor      # checks that everything is in place
```

Then make your first video. `--stand-in` uses free placeholder pictures and tones: nothing is called and nothing is spent.

```bash
cp spec/examples/explainer-english.video.spec.md .
topslate spec check explainer-english.video.spec.md
topslate run explainer-english.video.spec.md --stand-in --preset draft-360
```

```text
explainer-english.video.spec.md: ok. "How a heat pump works", 4 scenes, about 28.5 seconds, format 1.0.0.
...
Made 13 things, reused 0, spent $0.00.
explainer-english.topslate/renders/explainer-english.draft-360.mp4
  39.0 s · 935 frames · 7.5× real time
  ok  streams: video h264, audio aac
  ok  picture size: 640×360, expected 640×360
  ok  loudness: -14.0 LUFS (target -14), true peak -12.0 dBTP (ceiling -1.0)
```

The video, its captions (`.srt`, `.vtt`) and the project are written beside the script. Five example scripts, in English, Hindi and Marathi, are in [`spec/examples/`](spec/examples/).

**With a real provider** (Gemini, with your own key from `topslate key set gemini`), the same commands show the price and stop until you add `--approve DOLLARS`. All prices, and the free routes, are on [What things cost](docs/guide/what-things-cost.md).

## 🧰 What it can do today

**Make videos**
- 📝 **Script to video**: pictures, voice, music, captions lit word by word, camera moves and callouts, checked for size, length and loudness before it says "done".
- 💡 **Idea to script**: a sentence or two becomes a researched script (with sources when the model can search the web).
- 📐 **Wide 16:9 or tall 9:16**, in 1080p or 4K, with presets that keep text inside Moj's and ShareChat's safe areas.

**Work with your own footage**
- 🎙️ **A long talk to short clips**: import it, hear every word, pick the best moments, and get captioned 9:16 clips with smooth reframing. Tried on a real 38-minute Marathi talk. → [guide](docs/guide/footage-to-clips.md)
- ✂️ **Edit by transcript**, trim and slip with undo, cut without re-encoding where possible.
- 🎞️ **Hand off to your editor**: OTIO and EDL export for DaVinci Resolve, Kdenlive and others.

**Run on your own computer**
- 🗣️ **Local voice**: Indic Parler-TTS for Indian languages (rated 4 of 5 in Hindi and Marathi), or your own recordings in any language.
- ⏱️ **Local word timings** with whisper.cpp.
- ✍️ **Local script writer** through any OpenAI-compatible server, such as `llama-server` with Qwen3-8B. → [guide](docs/guide/local-models.md)

**Work with AI assistants**
- 💬 `topslate chat`: talk about a project with Claude, Gemini, OpenAI-compatible or local models. It says what it plans before it acts and records every turn.
- 🔌 `topslate mcp`: ten tools for any MCP client, behind a policy engine. Read the [threat model](docs/process/threat-model.md) first.

**The desktop app** (in progress): Home, Generate, Models, a multi-track Studio editor that plays 2,000 scenes at 60 frames a second, and the Queue with today's spending.

## 🆚 How it compares

| | TopSlate | Typical cloud AI video app |
|---|---|---|
| When you see the price | Before anything runs, in dollars | Often in credits; varies by app |
| How spending is approved | You type the amount | Usually a plan or a credit balance |
| Change one sentence | That scene is made again; the rest is reused | Varies by app |
| Where it runs | Your Mac; any step can be local | Their servers |
| Your files and keys | On your computer; keys in the Keychain | In their account |
| Languages | Your script in your language; captions in 12 writing systems | Varies by app |
| Your own AI agent | Yes, over MCP, with limits you set | Varies by app |
| Source code | Open, Apache-2.0 | Closed |

Cloud apps are more polished today and run on any device. TopSlate is early. It is for people who want control over money, files and languages.

## 🗺️ Roadmap

| Stage | What | State |
|---|---|---|
| Engine | Script to video, prices, cache, checks | ✅ Done |
| Agents | MCP server, chat, policy engine | ✅ Done |
| Languages and local models | 12 writing systems, local voice, timings, text | ✅ Done |
| Footage | Import, transcript editing, clips, reframing, OTIO | ✅ Done |
| Desktop app | Home, Generate, Models, Studio, Queue | 🛠️ In progress |
| Export and share, Library, polish tools | | ⏳ Next |
| Operator | Missions, a daily report, a review queue, publishing through official APIs | ⏳ Planned |
| More languages | Translation, and dubbing in your own consented voice | ⏳ Planned |
| Release | A signed Mac app | ⏳ Planned |

The full plan, and a ledger of every task with what was measured, are in [`docs/plan/`](docs/plan/).

## ❓ FAQ

<details><summary><b>Is it free?</b></summary>

The program is free and open source. A real provider (Gemini today) charges you directly, with your own key, at the prices shown before each step. With the local models and your own pictures, a whole video can be made with no cloud call at all.
</details>

<details><summary><b>Does it run on Windows or Linux?</b></summary>

Not yet. Today it is macOS on Apple silicon only.
</details>

<details><summary><b>Is it safe to give my AI agent access?</b></summary>

The agent reaches only the folders you name, may approve at most the amount you set for each call, and has no tool to delete, change a limit or read a key. Ten adversarial injection tests are part of the test suite. It is not audited: read the [threat model](docs/process/threat-model.md), which also says what it does not stop.
</details>

<details><summary><b>Which languages does it support?</b></summary>

The script can be in any language your text and voice models know. Captions are drawn in 12 writing systems: Latin, Greek, Cyrillic and nine Indian scripts. Arabic, Chinese, Japanese and Korean are not drawn yet; a script that needs them is stopped before the render and the characters are named. **Listened to by native speakers so far:** English, Hindi and Marathi. The cloud provider's Hindi and Marathi voices were rated 2 of 5 (2026-11-13), the local Indic voice 4 of 5. In every language, have a person listen before you publish.
</details>

## 🤝 Contribute

Bug reports, ideas and pull requests are welcome. Start with [CONTRIBUTING.md](CONTRIBUTING.md). Every change starts with a test that fails, and `scripts/check.sh` must pass. Security problems go through [SECURITY.md](SECURITY.md), never a public issue.

Good places to start:
- 🌍 **Your language**: make a short video in your language, listen to it, and tell us what is wrong. Native-speaker reports are the most valuable thing you can give.
- 🎨 **Presets**: platform sizes and safe areas live in `data/`, not in code.
- 📖 **Docs**: try a guide and say where you got stuck.

## ⭐ Support the project

If TopSlate is useful to you, a star helps other creators find it. Sharing a video you made with it helps even more.

## 📚 Learn more

- [Command reference](docs/guide/commands.md) (generated from the program) · [Languages: Hindi and Marathi guide](docs/guide/hindi-marathi.md) · [Export for platforms](docs/guide/export-for-platforms.md)
- [The script format](spec/SPEC.md), with a [JSON Schema](spec/video.spec.schema.json)
- [Architecture](docs/dev/ARCHITECTURE.md) · [Decision records](docs/adr/) · [Adding a provider](docs/dev/adding-a-provider.md)
- [Benchmark results](bench/RESULTS.md) · [Changelog](CHANGELOG.md)

## Licence

Apache-2.0 ([`LICENSE`](LICENSE), [`NOTICE`](NOTICE)). Bundled fonts keep their own licence (SIL Open Font License 1.1). Contributions are signed off ([CONTRIBUTING.md](CONTRIBUTING.md)).
