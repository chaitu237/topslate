# The Indic Parler-TTS environment (F2b)

The local Hindi and Marathi voice runs in Python, outside the `topslate` program and outside this
repository, in `~/Library/Application Support/TopSlate/sidecars/parler/`. This folder only records how
that environment was made, so it can be made again exactly.

- `requirements.lock`: the 97 packages installed on 2026-11-15 (`uv pip freeze`), including the two
  from GitHub at the commits used: `parler-tts` (Apache-2.0) at `d108732c…` and
  `descript-audiotools` (MIT) at `348ebf20…`.
- Made with: `uv venv --python 3.12 .venv` and
  `uv pip install "parler-tts @ git+https://github.com/huggingface/parler-tts.git"`.
- One change after the install: `sentencepiece` 0.2.3 needs `protobuf` 5 or newer, which
  `descript-audiotools` does not allow, so it is pinned to 0.2.0 (`uv pip install "sentencepiece==0.2.0"`).
- Measured: 1.1 GB on disk; `torch` 2.15.0 sees the Apple GPU (MPS).
- The description tokenizer (`google/flan-t5-large`, Apache-2.0; tokenizer files only, 3.1 MB) is in
  `…/parler/hf`, Hugging Face's cache for this environment (`HF_HOME`).
- The model (`ai4bharat/indic-parler-tts`, Apache-2.0, gated, 3.75 GB) is downloaded by the owner,
  with their own Hugging Face sign-in, into `~/Library/Application Support/TopSlate/models/indic-parler-tts`.

Nothing here is downloaded by the studio itself, and the sidecar runs with `HF_HUB_OFFLINE=1`.

## The owner's step: signing in and downloading the model

1. Sign in at https://huggingface.co, open https://huggingface.co/ai4bharat/indic-parler-tts and
   accept its conditions.
2. Make a **read-only** token at https://huggingface.co/settings/tokens.
3. In Terminal, sign in (the token is typed at a hidden prompt):

       HF_HOME="$HOME/Library/Application Support/TopSlate/sidecars/parler/hf" "$HOME/Library/Application Support/TopSlate/sidecars/parler/.venv/bin/hf" auth login

4. Download the model (3.75 GB):

       HF_HOME="$HOME/Library/Application Support/TopSlate/sidecars/parler/hf" "$HOME/Library/Application Support/TopSlate/sidecars/parler/.venv/bin/hf" download ai4bharat/indic-parler-tts --local-dir "$HOME/Library/Application Support/TopSlate/models/indic-parler-tts"
