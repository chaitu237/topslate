# Showcase, step 1: a voice recording for every spoken scene of samples/showcase/showcase.json,
# named as TopSlate's --voices expects (scene_01.wav ...), one folder per video, in voices.zip.
# Kokoro for English, Spanish and Hindi; MMS-TTS for Marathi, and for any language Kokoro cannot do.
# needs: kokoro misaki[en] soundfile transformers accelerate uroman
# inputs: samples/showcase/showcase.json
# outputs: voices.zip
# timeout: 2400
import json, os, subprocess, time, zipfile, numpy as np, soundfile as sf, torch
subprocess.run(["apt-get", "-qq", "install", "-y", "espeak-ng"], capture_output=True)
show = json.load(open("/content/showcase.json"))
root = "/content/showcase/voices"
mms = {"en": "facebook/mms-tts-eng", "es": "facebook/mms-tts-spa", "hi": "facebook/mms-tts-hin", "mr": "facebook/mms-tts-mar"}
def by_mms(lang, texts):
    from transformers import VitsModel, AutoTokenizer
    model_id = mms[lang]
    tok = AutoTokenizer.from_pretrained(model_id); model = VitsModel.from_pretrained(model_id).to("cuda")
    out = []
    for t in texts:
        if getattr(tok, "is_uroman", False):
            import uroman; t = uroman.Uroman().romanize_string(t)
        ids = tok(t, return_tensors="pt").to("cuda")
        with torch.no_grad():
            wav = model(**ids).waveform[0].cpu().numpy()
        out.append((wav, model.config.sampling_rate))
    return out, model_id
def by_kokoro(lang_code, voice, texts):
    from kokoro import KPipeline
    pipe = KPipeline(lang_code=lang_code)
    out = []
    for t in texts:
        parts = [a for _, _, a in pipe(t, voice=voice)]
        out.append((np.concatenate([p.numpy() if hasattr(p, "numpy") else p for p in parts]), 24000))
    return out, f"kokoro {voice}"
for v in show["videos"]:
    spoken = [(f"scene_{i+1:02d}", s["narration"]) for i, s in enumerate(v["scenes"]) if "clip" not in s]
    texts = [t for _, t in spoken]
    t0 = time.time(); engine = None
    if v["voice"]["engine"] == "kokoro":
        try:
            wavs, engine = by_kokoro(v["voice"]["lang"], v["voice"]["name"], texts)
        except Exception as e:
            print(f"kokoro failed for {v['id']}: {e!r}", flush=True)
    if engine is None:
        wavs, engine = by_mms(v["language"], texts)
    os.makedirs(f"{root}/{v['id']}", exist_ok=True)
    lengths = {}
    for (scene, _), (wav, rate) in zip(spoken, wavs):
        sf.write(f"{root}/{v['id']}/{scene}.wav", wav, rate)
        lengths[scene] = round(len(wav) / rate, 2)
    print("RESULT " + json.dumps({"video": v["id"], "engine": engine, "scenes": len(spoken), "seconds": lengths, "took_s": round(time.time() - t0, 1)}, ensure_ascii=False), flush=True)
with zipfile.ZipFile("/content/voices.zip", "w") as z:
    for d, _, fs in os.walk(root):
        for f in fs:
            z.write(os.path.join(d, f), os.path.relpath(os.path.join(d, f), root))
