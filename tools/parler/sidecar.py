"""The Indic Parler-TTS sidecar: a voice for the studio, speaking its protocol
(docs/dev/sidecar-protocol.md) on standard input and output.

It is started by `topslate sidecar parler`, which writes this file into the sidecar's folder and runs
it with that folder's Python, with Hugging Face's offline switch on. The model is loaded the first
time a line is spoken, and kept.

With TOPSLATE_PARLER_FAKE=1 it uses no model and only Python's standard library: each line is a
quiet tone, 400 ms a word. That mode exists for TopSlate's tests.
"""

import argparse
import hashlib
import json
import math
import os
import struct
import sys
import wave

RATE_FAKE = 24000


def sha256_of(path):
    digest = hashlib.sha256()
    with open(path, "rb") as f:
        for piece in iter(lambda: f.read(1 << 20), b""):
            digest.update(piece)
    return digest.hexdigest()


def write_wav(path, samples, rate):
    """Writes 16-bit mono samples (floats from -1 to 1) to a new file at `path`."""
    fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o644)
    with os.fdopen(fd, "wb") as raw, wave.open(raw, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(rate)
        w.writeframes(b"".join(struct.pack("<h", int(max(-1.0, min(1.0, s)) * 32767)) for s in samples))


class Voice:
    def __init__(self, args):
        self.model_dir = args.model
        self.template = args.description
        self.speakers = dict(pair.split("=", 1) for pair in args.speaker)
        self.known = {name for pair in args.known for name in pair.split("=", 1)[1].split(",")}
        self.known |= set(self.speakers.values())
        self.default_language = args.default_language
        self.fake = os.environ.get("TOPSLATE_PARLER_FAKE") == "1"
        self.model = None

    def hello(self):
        weights = os.path.join(self.model_dir, "model.safetensors")
        if not os.path.isfile(weights) or not os.path.isfile(os.path.join(self.model_dir, "config.json")):
            return {"ok": False, "error": f"the model is not in {self.model_dir}; tools/parler/README.md says how to get it"}
        return {
            "ok": True,
            "name": "indic-parler-tts",
            "protocol": 1,
            "kind": "speech",
            "languages": sorted(self.speakers),
            "model": {"file": "model.safetensors", "sha256": sha256_of(weights)},
            "peak_memory_mb": 7000,
            "seconds_per_audio_minute": 600.0,
            "cost_micros_per_audio_minute": 0,
        }

    def speaker_for(self, voice, language):
        """A voice the model knows by name is used as it is; any other name (such as a cloud
        voice's) means the default speaker for the language."""
        if voice in self.known:
            return voice
        return self.speakers.get(language or self.default_language, self.speakers[self.default_language])

    def load(self):
        import torch
        from parler_tts import ParlerTTSForConditionalGeneration
        from transformers import AutoTokenizer

        device = "mps" if torch.backends.mps.is_available() else "cpu"
        model = ParlerTTSForConditionalGeneration.from_pretrained(self.model_dir).to(device)
        tokenizer = AutoTokenizer.from_pretrained(self.model_dir)
        description_tokenizer = AutoTokenizer.from_pretrained(model.config.text_encoder._name_or_path)
        # Kept only when all of it loaded: a load that failed half way is tried again next time.
        self.torch, self.device = torch, device
        self.tokenizer, self.description_tokenizer = tokenizer, description_tokenizer
        self.model = model

    def speech(self, request):
        text, out = request.get("text"), request.get("out")
        if not text or not out:
            return {"ok": False, "error": "a speech request needs `text` and `out`"}
        speaker = self.speaker_for(request.get("voice"), request.get("language"))
        description = self.template.replace("{speaker}", speaker)
        if self.fake:
            words = max(1, len(text.split()))
            count = RATE_FAKE * 400 * words // 1000
            write_wav(out, (0.1 * math.sin(2 * math.pi * 220 * n / RATE_FAKE) for n in range(count)), RATE_FAKE)
            return {"ok": True, "out": out, "audio_ms": count * 1000 // RATE_FAKE, "speaker": speaker, "description": description, "offline": os.environ.get("HF_HUB_OFFLINE"), "hf_home": os.environ.get("HF_HOME")}
        if self.model is None:
            self.load()
        d = self.description_tokenizer(description, return_tensors="pt").to(self.device)
        p = self.tokenizer(text, return_tensors="pt").to(self.device)
        with self.torch.no_grad():
            audio = self.model.generate(
                input_ids=d.input_ids, attention_mask=d.attention_mask,
                prompt_input_ids=p.input_ids, prompt_attention_mask=p.attention_mask,
            )
        samples = audio.cpu().float().numpy().squeeze().tolist()
        rate = self.model.config.sampling_rate
        if not samples:
            return {"ok": False, "error": "the model made no sound for this line"}
        write_wav(out, samples, rate)
        return {"ok": True, "out": out, "audio_ms": len(samples) * 1000 // rate, "speaker": speaker}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--model", required=True)
    parser.add_argument("--description", required=True)
    parser.add_argument("--speaker", action="append", default=[], help="language=Name: the default")
    parser.add_argument("--known", action="append", default=[], help="language=Name,Name: all the model has")
    parser.add_argument("--default-language", default="hi")
    voice = Voice(parser.parse_args())
    for line in sys.stdin:
        try:
            request = json.loads(line)
        except ValueError:
            request = {}
        op = request.get("op")
        try:
            if op == "hello":
                answer = voice.hello()
            elif op == "health":
                answer = {"ok": True}
            elif op == "speech":
                answer = voice.speech(request)
            elif op == "shutdown":
                break
            else:
                answer = {"ok": False, "error": "that is not something this sidecar does"}
        except Exception as e:  # the studio is told, and the sidecar stays up
            answer = {"ok": False, "error": f"{type(e).__name__}: {e}"[:500]}
        sys.stdout.write(json.dumps(answer, ensure_ascii=False) + "\n")
        sys.stdout.flush()


if __name__ == "__main__":
    main()
