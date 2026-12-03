# The sidecar protocol, version 1

A **sidecar** is a separate program that runs a local model (a voice, or a speech recogniser) for the
studio. The studio starts it, talks to it in JSON, and stops it. The model is never loaded into the
studio itself, so a model that crashes, hangs or uses too much memory cannot take the studio down
(`docs/adr/0008-local-models-as-sidecars.md`).

**Status.** The protocol and the code that speaks it (`crates/topslate-sidecar`) are built and tested
with a stand-in sidecar and with small programs that break the protocol on purpose. The `topslate`
program uses it (F1b): `--voice-provider NAME` and `--recogniser NAME` on `estimate`, `generate` and
`run` choose a sidecar from `data/sidecars.toml`, the project remembers the choice (`default` goes
back), and `topslate doctor` starts each one and says whether it works. Two real sidecars exist:
`whisper-small` (F3), which hears word timings with whisper.cpp and its small model, and
`parler-indic` (F2b), a Hindi and Marathi voice with Indic Parler-TTS, written in Python. Both are
described below, as is how to add one. For using them, see `docs/guide/local-models.md`.

## How they talk

- The studio writes one JSON object on one line to the sidecar's standard input, and reads one JSON
  object on one line from its standard output. One request, one answer, in turn.
- The sidecar's error output is thrown away. Anything a person needs to know goes in an answer.
- Every answer has `"ok": true` or `"ok": false`. With `false` it has `"error"`: a sentence for the
  person, such as which file to install. A refusal like this does not end the sidecar.
- Text is UTF-8. A line break inside a text is written as `\n` by JSON, so a text can never start a
  new request.

## Requests and answers

| The studio sends | The sidecar answers |
|---|---|
| `{"op":"hello","protocol":1}` | `{"ok":true,"name":"…","protocol":1,"kind":"speech"` or `"transcribe","languages":["hi","mr"],"model":{"file":"…","sha256":"…"}` or `null,"peak_memory_mb":900,"seconds_per_audio_minute":12.0,"cost_micros_per_audio_minute":0}` |
| `{"op":"health"}` | `{"ok":true}` |
| `{"op":"speech","text":"…","language":"hi"` or `null,"voice":"…"` or `null,"out":"/absolute/path.wav"}` | `{"ok":true,"out":"/absolute/path.wav","audio_ms":4200}` after writing the recording at exactly `out` |
| `{"op":"transcribe","audio":"/absolute/path","audio_ms":4200,"language":"hi"` or `null,"hint":"the script"` or `null}` | `{"ok":true,"words":[{"text":"…","start_ms":0,"end_ms":350}, …]}` |
| `{"op":"shutdown"}` | nothing; it exits |

About the hello: `name` is letters, digits, `-`, `_` and `.`; `kind` is the one thing the sidecar does;
`model` names the model file and its SHA-256 so the studio can check it against the model registry
(task F8); `peak_memory_mb` is the most memory it will use; `seconds_per_audio_minute` is how long it
takes for a minute of audio on this machine; the cost is in millionths of a dollar and is 0 for a
local model. A hello with a field missing, or with a field the protocol does not have, is refused.

## What the studio enforces

These limits are TopSlate's. Nothing a sidecar says can change them.

| Limit | What happens |
|---|---|
| Time to say hello and to answer a health check | Stopped when it runs out |
| Time for a request: a floor, plus the time the sidecar declared for that much audio, times a margin | Stopped when it runs out |
| Length of one answer | Stopped if longer |
| Memory: the sidecar's declared peak against what is free | Refused before any work |
| Protocol version | Another version is refused, and named |
| A recording | Must be a regular, non-empty file at exactly the path asked for; the path must be absolute and nothing may be there before; a link is not a recording |
| Word timings | Each word has text; words are in order; none ends before it starts or after the recording ends |
| A sidecar is asked only for its kind | Asking a voice to transcribe is an error and nothing is sent |

"Stopped" means the sidecar **and every program it started** are killed (it runs in a process group of
its own), and it is not used again. The same happens when a sidecar is no longer needed, and when the
studio's handle to it goes away for any reason.

## What is not enforced, stated plainly

- **Memory is declared, not measured.** A sidecar that says 900 MB and uses 9 GB is not stopped by
  this code.
- **A sidecar is a program run as you.** It can read and write anything you can. The check on a
  recording is about what the studio will *accept*, not about what the sidecar could do. Only run
  sidecars you trust, as with any program. (Threat model, T9: `docs/process/threat-model.md`.)
- **No network rule.** This code opens no connection, but it does not stop a sidecar from opening one.
- **Diagnostics are lost** unless the sidecar puts them in an `error` answer.
- A sidecar that moves itself to another process group can outlive the stop.

## The stand-in sidecar

`topslate sidecar stand-in speech` and `topslate sidecar stand-in transcribe` (the logic is in
`crates/topslate-sidecar/src/standin.rs`) speak the protocol with no model: the voice
writes a quiet tone, 400 ms a word; the recogniser returns the words of `hint` (or "word") spread
evenly. It is free, it is what the tests use, and at about 120 lines it is the shortest example of a
sidecar. A sidecar may be written in any language; these are in Rust.

## How the studio runs one

- The limits come from `data/sidecars.toml`: 120 s to start, 60 s floor for a request, a margin of 3,
  4 MB an answer, and a sidecar may declare at most 60% of this computer's **installed** memory
  (free memory is not measured).
- A sidecar's program is this program itself (`@topslate`), an absolute path, or a bare name looked for
  in the folder the `topslate` program is in and then in the folder named by `TOPSLATE_SIDECAR_DIR`. It
  is never looked for on the `PATH`. One that is not found stops the command before anything is made
  and says what to install.
- Only free sidecars are used: one that declares a price is refused, so an estimate of nothing for
  voices and word timings is always what is spent.
- One sidecar is started when first needed and kept for the rest of the run; if it has left, it is
  started again once. Work made by a sidecar is recorded as the sidecar's, so changing back to the
  provider's voice makes the voices again.
- Adding a sidecar today means adding an entry to `data/sidecars.toml` and rebuilding (the data
  files are built into the program). Adding one with a file and no rebuild is Phase G.

## Models and the registry

`data/models.toml` is the model registry: for each model file, what it is for, its licence (the SPDX
name, the page it was read on and the day), whether the publisher gates it, its size, its SHA-256
and where a person gets it. A model whose licence does not allow commercial use is not registered
at all. `topslate models list` shows the registry; `topslate models check FILE` hashes a file and says
which registered model it is, or that it is none (exit code 1). An entry is added by the task that
first uses a model, after its page is read. Three are registered today (`docs/guide/models.md`).

A sidecar that says in its hello that it uses a model whose SHA-256 is not in the registry is
refused, and the message says so. A person can pass `--allow-unlisted-model` to use it for one run;
it is not remembered, and an agent's tools have no such argument. When a chosen sidecar has work to
do, `generate` and `run` start it before anything is made, so a sidecar that cannot be used stops
the command before any money is spent. An estimate starts nothing.

What this does not do: **the studio trusts the hash the sidecar declares.** It does not read the
model file itself (it does not know where the sidecar keeps it). `topslate models check FILE` is how a
person checks the file they have.

## The whisper.cpp sidecar

`--recogniser whisper-small` hears word timings on this computer with whisper.cpp (MIT) and the
`ggml-small.bin` model (MIT, 488 MB, in the registry). It is `topslate sidecar whisper --model
ggml-small.bin`: it finds `whisper-cli` at `TOPSLATE_WHISPER_CLI`, `/opt/homebrew/bin` or
`/usr/local/bin` (never the `PATH`), finds the model in `~/Library/Application Support/TopSlate/models`
(or `TOPSLATE_MODELS_DIR`), declares the model's real SHA-256 in its hello (it hashes the file when it
starts), has each recording made into 16 kHz mono WAV by the media helper, runs `whisper-cli` with
one word to a segment, and sends the words back kept inside the recording and in order.

To set it up: `brew install whisper-cpp`, then put `ggml-small.bin` (from
https://huggingface.co/ggerganov/whisper.cpp) in the models folder. `topslate doctor` says whether it
is ready; `topslate models check FILE` says whether the file is the registered one.

Measured on an Apple M4 (2026-11-15), the small model: about 0.9 GB of memory; 1 to 2 seconds for 18
seconds of speech (10 seconds on the very first run). English sample: all 37 words right. Hindi and
Marathi samples (Phase A's cloud voices, rated 2 of 5): recognisable but misspelt, and Marathi had
Hindi words in it. Good enough for timing; **not** good enough to show the heard words.

## The Indic Parler-TTS sidecar

`--voice-provider parler-indic` speaks Hindi and Marathi with AI4Bharat's Indic Parler-TTS
(Apache-2.0, gated, 3.75 GB, in the registry). It is `topslate sidecar parler --speaker hi=Divya
--speaker mr=Sunita --known …`. The command writes the Python script built into the program
(`tools/parler/sidecar.py`) into `~/Library/Application Support/TopSlate/sidecars/parler/`. It then
replaces itself with that folder's Python, with `HF_HOME` set to the folder's own cache and
`HF_HUB_OFFLINE=1`, so nothing is fetched. When that Python is missing, the sidecar still speaks
the protocol, and it answers every request with what to install. The hello declares the SHA-256 of
the real weights file, hashed at start. The way a voice sounds comes from a sentence of description,
`data/prompts/parler-voice.v1.txt`.
The environment is set up as `tools/parler/README.md` says.

Measured on an Apple M4 (2026-11-15): 3.9 GB of memory at the peak; 40 s of speech in 113 s. It
declares 600 s of work for a minute of speech, to leave room.

## Adding a sidecar

1. **The model:** read its licence on its own page. If it does not allow commercial use, stop. Add
   an entry to `data/models.toml` with the page, the day, the size and the SHA-256
   (`docs/guide/models.md`).
2. **The program:** anything that reads JSON lines on standard input and writes them on standard
   output. Start from the stand-in (`crates/topslate-sidecar/src/standin.rs`, about 120 lines), or the
   Python one (`tools/parler/sidecar.py`). It must:
   - answer `hello` with every field and no extra one;
   - declare the hash of the model file it really loaded;
   - write a recording only at the exact `out` path it is given;
   - keep word timings in order and inside the recording;
   - say what is missing in an `error` answer, not on standard error, which is thrown away;
   - never download anything while it runs.
3. **The entry:** add a `[[sidecar]]` to `data/sidecars.toml` with its name, kind, command and
   arguments, its honest `seconds_per_audio_minute`, and an `install` sentence. Rebuild.
4. **The tests:** a test that the sidecar says what to install when its program or model is missing.
   A test against saved real output of the model, if it calls another program, as
   `crates/topslate-sidecar/tests/whisper.rs` does. A test that runs the real model may be marked
   `#[ignore]` and run by hand, because the model is not in the repository.
5. **Check:** `topslate doctor` starts it. A run with `--voice-provider NAME` or `--recogniser NAME`
   on a stand-in project passes its checks.

## Changing the protocol

A change that an existing sidecar would not understand gets a new version number, and this page says
what changed. The studio refuses a version it does not speak rather than guessing.
