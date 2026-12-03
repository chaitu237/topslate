# AI video: Wan 2.1 text-to-video 1.3B, 832x480, 33 frames. The text encoder (UMT5-XXL) does not fit
# beside the rest in the machine's 13 GB of memory, so it runs alone on the GPU first.
# needs: diffusers ftfy imageio imageio-ffmpeg transformers accelerate
# outputs: wan-chai.mp4
# timeout: 2400
import json, time, torch, gc
from transformers import AutoTokenizer, UMT5EncoderModel
mid = "Wan-AI/Wan2.1-T2V-1.3B-Diffusers"
prompt = "A clay cup of masala chai steaming on a wooden counter of a roadside tea stall at dawn, warm golden light, gentle camera push-in, cinematic"
neg = "blurry, distorted, low quality, text, watermark"
t0 = time.time()
tok = AutoTokenizer.from_pretrained(mid, subfolder="tokenizer")
enc = UMT5EncoderModel.from_pretrained(mid, subfolder="text_encoder", torch_dtype=torch.float16, device_map="cuda", low_cpu_mem_usage=True)
def embed(text):
    ids = tok([text], padding="max_length", max_length=512, truncation=True, return_tensors="pt").to("cuda")
    with torch.no_grad():
        e = enc(ids.input_ids, attention_mask=ids.attention_mask).last_hidden_state
    e[:, int(ids.attention_mask.sum()):] = 0
    return e
pe, ne = embed(prompt), embed(neg)
text_s = time.time() - t0
del enc; gc.collect(); torch.cuda.empty_cache(); torch.cuda.reset_peak_memory_stats()
from diffusers import AutoencoderKLWan, WanPipeline
from diffusers.utils import export_to_video
vae = AutoencoderKLWan.from_pretrained(mid, subfolder="vae", torch_dtype=torch.float32)
pipe = WanPipeline.from_pretrained(mid, vae=vae, text_encoder=None, tokenizer=None, torch_dtype=torch.float16).to("cuda")
t0 = time.time()
frames = pipe(prompt_embeds=pe, negative_prompt_embeds=ne, height=480, width=832, num_frames=33, guidance_scale=5.0, num_inference_steps=20).frames[0]
took = time.time() - t0
export_to_video(frames, "/content/wan-chai.mp4", fps=16)
print("RESULT " + json.dumps({"model": mid, "size": "832x480", "frames": 33, "video_s": round(33 / 16, 1), "steps": 20, "took_s": round(took), "text_encoder_s": round(text_s), "finite": bool(torch.isfinite(pe).all()), "gpu_peak_gb": round(torch.cuda.max_memory_allocated() / 1e9, 1)}), flush=True)
