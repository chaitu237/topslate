# Music: MusicGen small makes 10 s of background music from a description.
# needs: transformers accelerate scipy
# outputs: musicgen.wav
# timeout: 1200
import json, time, torch, scipy.io.wavfile
from transformers import AutoProcessor, MusicgenForConditionalGeneration
mid = "facebook/musicgen-small"
t0 = time.time()
proc = AutoProcessor.from_pretrained(mid)
model = MusicgenForConditionalGeneration.from_pretrained(mid).to("cuda")
load = time.time() - t0
inputs = proc(text=["calm morning sitar and soft tabla, warm, for a short documentary"], padding=True, return_tensors="pt").to("cuda")
t0 = time.time()
audio = model.generate(**inputs, max_new_tokens=500)  # about 10 s at 50 tokens a second
took = time.time() - t0
rate = model.config.audio_encoder.sampling_rate
wav = audio[0, 0].cpu().numpy()
scipy.io.wavfile.write("/content/musicgen.wav", rate, wav)
print("RESULT " + json.dumps({"model": mid, "music_s": round(len(wav) / rate, 1), "took_s": round(took, 1), "load_s": round(load), "gpu_gb": round(torch.cuda.max_memory_allocated() / 1e9, 1)}), flush=True)
