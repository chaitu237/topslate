# Rendering on Colab: how fast the machine encodes 1080p H.264 with NVIDIA's encoder (NVENC) against
# the software encoder (libx264, GPL, which TopSlate's own helper leaves out), from a test pattern.
# timeout: 900
import json, subprocess, time
src = ["-f", "lavfi", "-i", "testsrc2=size=1920x1080:rate=30:duration=30"]
for name, codec in [("h264_nvenc", ["-c:v", "h264_nvenc", "-preset", "p4", "-b:v", "8M"]), ("libx264", ["-c:v", "libx264", "-preset", "medium", "-b:v", "8M"])]:
    t0 = time.time()
    done = subprocess.run(["ffmpeg", "-hide_banner", "-v", "error", "-y", *src, *codec, f"/content/{name}.mp4"], capture_output=True, text=True)
    took = time.time() - t0
    print("RESULT " + json.dumps({"encoder": name, "ok": done.returncode == 0, "video_s": 30, "frames": 900, "took_s": round(took, 1), "fps": round(900 / took, 1), "x_real_time": round(30 / took, 1), "error": done.stderr.strip()[-200:]}), flush=True)
