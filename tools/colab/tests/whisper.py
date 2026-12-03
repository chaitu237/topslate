# Speech to text: Whisper small against large-v3, on 60 s of the Marathi talk and the Hindi voice.
# needs: transformers accelerate librosa
# inputs: samples/real-run/colab/inputs/marathi-talk-60s.wav samples/real-run/colab/inputs/hindi-voice.wav
# outputs: whisper-small-marathi.txt whisper-small-hindi.txt whisper-large-v3-marathi.txt whisper-large-v3-hindi.txt
# timeout: 1500
import json, time, torch, librosa
from transformers import pipeline
for model in ["openai/whisper-small", "openai/whisper-large-v3"]:
    t0 = time.time()
    asr = pipeline("automatic-speech-recognition", model=model, torch_dtype=torch.float16, device="cuda:0")
    load = time.time() - t0
    for name, lang in [("marathi-talk-60s.wav", "marathi"), ("hindi-voice.wav", "hindi")]:
        audio, sr = librosa.load(f"/content/{name}", sr=16000)
        t0 = time.time()
        out = asr(audio.copy(), chunk_length_s=30, batch_size=4, generate_kwargs={"language": lang, "task": "transcribe"}, return_timestamps=True)
        took = time.time() - t0
        secs = len(audio) / sr
        open(f"/content/{model.split('/')[1]}-{lang}.txt", "w").write(out["text"])
        print("RESULT " + json.dumps({"model": model, "language": lang, "speech_s": round(secs), "took_s": round(took, 1), "x_real_time": round(secs / took, 2), "load_s": round(load), "gpu_peak_gb": round(torch.cuda.max_memory_allocated() / 1e9, 1)}), flush=True)
    del asr; torch.cuda.empty_cache(); torch.cuda.reset_peak_memory_stats()
