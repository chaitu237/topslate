# Translation: IndicTrans2 (distilled, 200M) turns the English heat-pump script into Hindi and
# Marathi, sentence by sentence (K3). A native reader judges the output.
# needs: transformers accelerate sentencepiece IndicTransToolkit
# outputs: indictrans2-hindi.txt indictrans2-marathi.txt
# timeout: 1200
import json, time, torch
from transformers import AutoTokenizer, AutoModelForSeq2SeqLM
from IndicTransToolkit.processor import IndicProcessor
lines = [
    "A heat pump moves heat; it does not make it.",
    "In winter it takes heat from the cold air outside and brings it indoors.",
    "In summer it runs the other way and works as an air conditioner.",
    "That is why it uses far less electricity than a heater that burns fuel.",
]
mid = "ai4bharat/indictrans2-en-indic-dist-200M"
t0 = time.time()
tok = AutoTokenizer.from_pretrained(mid, trust_remote_code=True)
model = AutoModelForSeq2SeqLM.from_pretrained(mid, trust_remote_code=True, torch_dtype=torch.float16).to("cuda")
ip = IndicProcessor(inference=True)
load = time.time() - t0
for lang, code in [("hindi", "hin_Deva"), ("marathi", "mar_Deva")]:
    batch = ip.preprocess_batch(lines, src_lang="eng_Latn", tgt_lang=code)
    enc = tok(batch, truncation=True, padding="longest", return_tensors="pt").to("cuda")
    t0 = time.time()
    with torch.no_grad():
        out = model.generate(**enc, max_length=256, num_beams=5, use_cache=True)
    took = time.time() - t0
    text = tok.batch_decode(out, skip_special_tokens=True, clean_up_tokenization_spaces=True)
    text = ip.postprocess_batch(text, lang=code)
    open(f"/content/indictrans2-{lang}.txt", "w").write("\n".join(text))
    print("RESULT " + json.dumps({"model": mid, "language": lang, "sentences": len(lines), "took_s": round(took, 2), "load_s": round(load), "gpu_gb": round(torch.cuda.max_memory_allocated() / 1e9, 1), "first": text[0]}, ensure_ascii=False), flush=True)
