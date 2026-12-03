# Word timings for captions: Whisper large-v3 with a time for every word, on the Hindi voice. TopSlate
# lights captions word by word, so each word needs its own start and end.
# needs: transformers accelerate librosa
# inputs: samples/real-run/colab/inputs/hindi-voice.wav
# outputs: word-timings-hindi.json
# timeout: 1200
import json, time, torch, librosa
from transformers import pipeline
asr = pipeline("automatic-speech-recognition", model="openai/whisper-large-v3", torch_dtype=torch.float16, device="cuda:0")
audio, sr = librosa.load("/content/hindi-voice.wav", sr=16000)
t0 = time.time()
out = asr(audio.copy(), chunk_length_s=30, batch_size=4, return_timestamps="word", generate_kwargs={"language": "hindi", "task": "transcribe"})
took = time.time() - t0
words = [{"word": c["text"].strip(), "start": c["timestamp"][0], "end": c["timestamp"][1]} for c in out["chunks"]]
json.dump(words, open("/content/word-timings-hindi.json", "w"), ensure_ascii=False, indent=1)
missing = sum(1 for w in words if w["start"] is None or w["end"] is None)
print("RESULT " + json.dumps({"model": "openai/whisper-large-v3", "language": "hindi", "speech_s": round(len(audio) / sr), "words": len(words), "words_without_times": missing, "took_s": round(took, 1), "first_words": words[:6]}, ensure_ascii=False), flush=True)
