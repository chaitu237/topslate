# Pictures: SDXL-Turbo (512x512, 1 step) and SDXL (1344x768, 16:9, 25 steps); one warm-up each.
# needs: diffusers transformers accelerate
# outputs: sdxl-turbo.png sdxl-base.png
# timeout: 1800
import json, time, torch, gc
from diffusers import AutoPipelineForText2Image
prompt = "A clay cup of masala chai steaming on a wooden counter of a roadside tea stall at dawn, warm golden light, cinematic photo"
for name, mid, steps, guide, w, h in [("sdxl-turbo", "stabilityai/sdxl-turbo", 1, 0.0, 512, 512), ("sdxl-base", "stabilityai/stable-diffusion-xl-base-1.0", 25, 6.0, 1344, 768)]:
    t0 = time.time()
    pipe = AutoPipelineForText2Image.from_pretrained(mid, torch_dtype=torch.float16, variant="fp16").to("cuda")
    load = time.time() - t0
    pipe(prompt=prompt, num_inference_steps=steps, guidance_scale=guide, width=w, height=h)
    torch.cuda.synchronize(); t0 = time.time()
    img = pipe(prompt=prompt, num_inference_steps=steps, guidance_scale=guide, width=w, height=h).images[0]
    torch.cuda.synchronize(); took = time.time() - t0
    img.save(f"/content/{name}.png")
    print("RESULT " + json.dumps({"model": mid, "size": f"{w}x{h}", "steps": steps, "per_picture_s": round(took, 1), "load_s": round(load), "gpu_peak_gb": round(torch.cuda.max_memory_allocated() / 1e9, 1)}), flush=True)
    del pipe; gc.collect(); torch.cuda.empty_cache(); torch.cuda.reset_peak_memory_stats()
