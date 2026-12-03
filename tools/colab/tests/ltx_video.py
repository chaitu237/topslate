# AI video, second option: LTX-Video, 768x512, 49 frames (about 2 s at 24 fps). Its text encoder
# (T5-XXL) runs alone on the GPU first, as for Wan.
# needs: diffusers transformers accelerate sentencepiece imageio imageio-ffmpeg
# outputs: ltx-chai.mp4
# timeout: 2400
import json, time, torch, gc
from transformers import T5TokenizerFast, T5EncoderModel
mid = "Lightricks/LTX-Video"
prompt = "A clay cup of masala chai steaming on a wooden counter of a roadside tea stall at dawn, warm golden light, gentle camera push-in, cinematic"
neg = "worst quality, inconsistent motion, blurry, jittery, distorted"
t0 = time.time()
tok = T5TokenizerFast.from_pretrained(mid, subfolder="tokenizer")
enc = T5EncoderModel.from_pretrained(mid, subfolder="text_encoder", torch_dtype=torch.float16, device_map="cuda", low_cpu_mem_usage=True)
def embed(text):
    ids = tok([text], padding="max_length", max_length=128, truncation=True, return_tensors="pt").to("cuda")
    with torch.no_grad():
        e = enc(ids.input_ids, attention_mask=ids.attention_mask).last_hidden_state
    return e, ids.attention_mask
pe, pm = embed(prompt); ne, nm = embed(neg)
text_s = time.time() - t0
finite = bool(torch.isfinite(pe).all())
del enc; gc.collect(); torch.cuda.empty_cache(); torch.cuda.reset_peak_memory_stats()
from diffusers import LTXPipeline
from diffusers.utils import export_to_video
pipe = LTXPipeline.from_pretrained(mid, text_encoder=None, tokenizer=None, torch_dtype=torch.float16).to("cuda")
t0 = time.time()
frames = pipe(prompt_embeds=pe, prompt_attention_mask=pm, negative_prompt_embeds=ne, negative_prompt_attention_mask=nm, width=768, height=512, num_frames=49, num_inference_steps=30).frames[0]
took = time.time() - t0
export_to_video(frames, "/content/ltx-chai.mp4", fps=24)
print("RESULT " + json.dumps({"model": mid, "size": "768x512", "frames": 49, "video_s": round(49 / 24, 1), "steps": 30, "took_s": round(took), "text_encoder_s": round(text_s), "finite": finite, "gpu_peak_gb": round(torch.cuda.max_memory_allocated() / 1e9, 1)}), flush=True)
