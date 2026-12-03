# Script writing: Qwen3-14B in 4-bit writes a 4-scene script in Hindi and in Marathi, told not to
# invent figures or sources (the F6 worry about the 8B model).
# needs: transformers accelerate bitsandbytes
# outputs: qwen14b-hindi.txt qwen14b-marathi.txt
# timeout: 2400
import json, time, torch
from transformers import AutoTokenizer, AutoModelForCausalLM, BitsAndBytesConfig
mid = "Qwen/Qwen3-14B"
t0 = time.time()
tok = AutoTokenizer.from_pretrained(mid)
q = BitsAndBytesConfig(load_in_4bit=True, bnb_4bit_quant_type="nf4", bnb_4bit_compute_dtype=torch.float16)
model = AutoModelForCausalLM.from_pretrained(mid, quantization_config=q, device_map="cuda", low_cpu_mem_usage=True)
load = time.time() - t0
asks = {
 "hindi": "बारिश के पानी को जमा करने (वर्षा जल संचयन) पर 30 सेकंड के वीडियो के लिए 4 दृश्यों की हिंदी स्क्रिप्ट लिखिए। हर दृश्य: एक शीर्षक और एक-दो छोटे वाक्य। कोई आँकड़ा या स्रोत न गढ़ें; अगर आँकड़ा नहीं पता तो न लिखें।",
 "marathi": "पावसाचे पाणी साठवण्यावर 30 सेकंदांच्या व्हिडिओसाठी 4 दृश्यांची मराठी स्क्रिप्ट लिहा. प्रत्येक दृश्य: एक शीर्षक आणि एक-दोन लहान वाक्ये. कोणतीही आकडेवारी किंवा स्रोत रचू नका; माहीत नसल्यास लिहू नका.",
}
for lang, ask in asks.items():
    text = tok.apply_chat_template([{"role": "user", "content": ask}], tokenize=False, add_generation_prompt=True, enable_thinking=False)
    ids = tok(text, return_tensors="pt").to("cuda")
    t0 = time.time()
    out = model.generate(**ids, max_new_tokens=500, do_sample=False)
    took = time.time() - t0
    n = out.shape[1] - ids.input_ids.shape[1]
    reply = tok.decode(out[0][ids.input_ids.shape[1]:], skip_special_tokens=True)
    open(f"/content/qwen14b-{lang}.txt", "w").write(reply)
    print("RESULT " + json.dumps({"model": mid + " (4-bit nf4)", "language": lang, "tokens": int(n), "took_s": round(took), "tokens_per_s": round(n / took, 1), "load_s": round(load), "gpu_gb": round(torch.cuda.max_memory_allocated() / 1e9, 1)}), flush=True)
