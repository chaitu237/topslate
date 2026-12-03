# Showcase, step 3: a Wan 2.1 (1.3B) clip for every clip scene of samples/showcase/showcase.json,
# upright 480x832 for 9:16 videos, 49 frames (about 3 s at 16 fps), named scene_NN.mp4.
# needs: diffusers ftfy imageio imageio-ffmpeg transformers accelerate
# inputs: samples/showcase/showcase.json
# outputs: clips.zip
# timeout: 3000
import json, os, time, gc, zipfile, torch
from transformers import AutoTokenizer, UMT5EncoderModel
show = json.load(open("/content/showcase.json"))
root = "/content/showcase/clips"
mid = "Wan-AI/Wan2.1-T2V-1.3B-Diffusers"
neg = "blurry, distorted, low quality, text, watermark, deformed hands"
say = lambda m: print(f"## {time.strftime('%H:%M:%S')} {m}", flush=True)
jobs = [(v, i, s) for v in show["videos"] for i, s in enumerate(v["scenes"]) if "clip" in s]
say(f"{len(jobs)} clips; loading the text encoder")
tok = AutoTokenizer.from_pretrained(mid, subfolder="tokenizer")
enc = UMT5EncoderModel.from_pretrained(mid, subfolder="text_encoder", torch_dtype=torch.float16, device_map="cuda", low_cpu_mem_usage=True)
def embed(text):
    ids = tok([text], padding="max_length", max_length=512, truncation=True, return_tensors="pt").to("cuda")
    with torch.no_grad():
        e = enc(ids.input_ids, attention_mask=ids.attention_mask).last_hidden_state
    e[:, int(ids.attention_mask.sum()):] = 0
    return e.cpu()
say("encoding the prompts")
embeds = [embed(s["clip"]) for _, _, s in jobs]
negative = embed(neg)
del enc; gc.collect(); torch.cuda.empty_cache()
from diffusers import AutoencoderKLWan, WanPipeline
from diffusers.utils import export_to_video
say("loading the video model")
vae = AutoencoderKLWan.from_pretrained(mid, subfolder="vae", torch_dtype=torch.float32)
pipe = WanPipeline.from_pretrained(mid, vae=vae, text_encoder=None, tokenizer=None, torch_dtype=torch.float16).to("cuda")
for (v, i, s), pe in zip(jobs, embeds):
    w, h = (832, 480) if v["aspect"] == "16:9" else (480, 832)
    os.makedirs(f"{root}/{v['id']}", exist_ok=True)
    say(f"making {v['id']} scene_{i+1:02d} at {w}x{h}")
    t0 = time.time()
    frames = pipe(prompt_embeds=pe.to("cuda"), negative_prompt_embeds=negative.to("cuda"), height=h, width=w, num_frames=49, guidance_scale=5.0, num_inference_steps=20).frames[0]
    export_to_video(frames, f"{root}/{v['id']}/scene_{i+1:02d}.mp4", fps=16)
    print("RESULT " + json.dumps({"video": v["id"], "scene": f"scene_{i+1:02d}", "size": f"{w}x{h}", "frames": 49, "took_s": round(time.time() - t0)}), flush=True)
with zipfile.ZipFile("/content/clips.zip", "w") as z:
    for d, _, fs in os.walk(root):
        for f in fs:
            z.write(os.path.join(d, f), os.path.relpath(os.path.join(d, f), root))
