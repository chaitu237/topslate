# Showcase, step 2: an SDXL picture for every picture scene of samples/showcase/showcase.json, at
# 1344x768 (16:9) or 768x1344 (9:16), named as TopSlate's --pictures expects (scene_01.png ...).
# needs: diffusers transformers accelerate
# inputs: samples/showcase/showcase.json
# outputs: pictures.zip
# timeout: 2400
import json, os, time, zipfile, torch
from diffusers import AutoPipelineForText2Image
show = json.load(open("/content/showcase.json"))
root = "/content/showcase/pictures"
pipe = AutoPipelineForText2Image.from_pretrained("stabilityai/stable-diffusion-xl-base-1.0", torch_dtype=torch.float16, variant="fp16").to("cuda")
neg = "text, letters, watermark, logo, blurry, deformed, extra fingers, low quality"
for v in show["videos"]:
    w, h = (1344, 768) if v["aspect"] == "16:9" else (768, 1344)
    os.makedirs(f"{root}/{v['id']}", exist_ok=True)
    t0 = time.time(); n = 0
    for i, s in enumerate(v["scenes"]):
        if "picture" not in s:
            continue
        g = torch.Generator("cuda").manual_seed(1000 + i)
        img = pipe(prompt=f"{s['picture']}, {show['style']}", negative_prompt=neg, width=w, height=h, num_inference_steps=25, guidance_scale=6.0, generator=g).images[0]
        img.save(f"{root}/{v['id']}/scene_{i+1:02d}.png"); n += 1
    print("RESULT " + json.dumps({"video": v["id"], "pictures": n, "size": f"{w}x{h}", "took_s": round(time.time() - t0), "per_picture_s": round((time.time() - t0) / max(n, 1), 1)}), flush=True)
with zipfile.ZipFile("/content/pictures.zip", "w") as z:
    for d, _, fs in os.walk(root):
        for f in fs:
            z.write(os.path.join(d, f), os.path.relpath(os.path.join(d, f), root))
