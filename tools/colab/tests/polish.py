# Polish tools: background removal (rembg, BiRefNet-general) and a 2x upscale (Stable Diffusion x2
# latent upscaler) of the SDXL picture.
# needs: rembg[gpu] onnxruntime-gpu diffusers transformers accelerate
# inputs: samples/real-run/colab/inputs/sdxl-base.png
# outputs: cutout.png upscaled.png
# timeout: 1500
import json, time, torch
from PIL import Image
img = Image.open("/content/sdxl-base.png").convert("RGB")
from rembg import remove, new_session
t0 = time.time()
sess = new_session("birefnet-general")
load = time.time() - t0
t0 = time.time()
cut = remove(img, session=sess)
took = time.time() - t0
cut.save("/content/cutout.png")
print("RESULT " + json.dumps({"tool": "background removal (rembg birefnet-general)", "size": f"{img.width}x{img.height}", "took_s": round(took, 1), "load_s": round(load)}), flush=True)
from diffusers import StableDiffusionLatentUpscalePipeline, StableDiffusionPipeline
small = img.resize((672, 384))
t0 = time.time()
up = StableDiffusionLatentUpscalePipeline.from_pretrained("stabilityai/sd-x2-latent-upscaler", torch_dtype=torch.float16).to("cuda")
load = time.time() - t0
t0 = time.time()
big = up(prompt="a clay cup of chai at dawn, sharp, detailed", image=small, num_inference_steps=20, guidance_scale=0).images[0]
took = time.time() - t0
big.save("/content/upscaled.png")
print("RESULT " + json.dumps({"tool": "2x upscale (sd-x2-latent-upscaler)", "from": "672x384", "to": f"{big.width}x{big.height}", "took_s": round(took, 1), "load_s": round(load), "gpu_gb": round(torch.cuda.max_memory_allocated() / 1e9, 1)}), flush=True)
