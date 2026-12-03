# The model registry

Reference. The registry is the list of local model files this program knows: what each is for,
what its licence allows, and how to tell that a file is the right one. It lives in
`data/models.toml` and is built into the program.

**The program itself is the up-to-date list:**

    topslate models list            # every registered model, with its licence and where to get it
    topslate models list --json
    topslate models check FILE      # hashes FILE and says which model it is, or that it is none

`models check` exits with 0 for a registered file, 1 for a file that is not registered (it prints the
file's size and SHA-256), and 2 for a file it cannot read.

## What an entry holds

| Field | Meaning |
|---|---|
| `name` | Lower-case letters, digits and `-` |
| `purpose` | `speech`, `transcribe`, `text` or `pictures` |
| `languages` | Language codes, such as `hi`, `mr`, `en` |
| `licence`, `licence_url`, `licence_read` | The SPDX licence name, the page it was read on, and the day |
| `commercial_use` | Must be `true`. A model that does not allow commercial use is not registered, and a Creative Commons "NC" licence is refused whatever the entry says |
| `gated` | `true` when the publisher asks for an account or an agreement before download |
| `bytes`, `sha256` | The file's exact size and SHA-256 |
| `get` | Where a person gets the file, in a sentence |

An entry with a field missing, a name or file listed twice, or a hash that is not 64 hex digits is
refused when the program reads the file. A test checks this.

## What is registered (2026-11-15)

The list below was copied from `topslate models list` on that day. If it differs from what the program
says, the program is right.

| Name | For | Licence | Gated | Size |
|---|---|---|---|---|
| `whisper-ggml-small` | Word timings (whisper.cpp) | MIT | no | 488 MB |
| `indic-parler-tts` | Hindi and Marathi voice | Apache-2.0 | yes | 3.75 GB |
| `qwen3-8b-q4-k-m` | Research and scripts | Apache-2.0 | no | 5.0 GB |

## How it is used

- A local voice or recogniser (a sidecar) declares in its first message which model file it uses,
  with the file's SHA-256. The program refuses a sidecar whose model is not in the registry, unless
  the person passes `--allow-unlisted-model` for that run.
- **The program trusts the hash the sidecar declares.** It does not read the model file itself.
  The two real sidecars hash the actual file when they start. A hostile sidecar could lie. Your own
  check is `topslate models check FILE`.
- The text model is not a sidecar: the text server is a separate program that you start. The registry
  entry tells you which file to use and lets you check it. The program does not check which model
  the server has loaded.
- The registry never downloads anything.

## Adding a model

An entry is added only after the model's licence was read on its own page, on the day written in the
entry. Nothing non-commercial is added. The size and hash come from the publisher's file list and
are checked against the downloaded file. Because data files are built in, adding one means editing
`data/models.toml` and rebuilding. Adding one without a rebuild is planned for Phase G.
