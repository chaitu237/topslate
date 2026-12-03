#!/usr/bin/env python3
"""Makes the showcase videos of samples/showcase/showcase.json with TopSlate, offline.

    python3 tools/showcase/make.py [VIDEO_ID ...]

The voices, pictures and clips come from the Colab jobs (tools/colab/tests/showcase_*.py), which
leave voices.zip, pictures.zip and clips.zip in samples/real-run/colab/showcase_*/. For each video:
each spoken scene lasts as long as its voice plus a breath; each clip scene as long as its clip;
the script file is written; the project is made; the clips are imported and set as footage scenes;
then `topslate run --offline` uses the pictures and voices as they are, times the words with the
local recogniser, makes no music and spends nothing. Everything lands in samples/real-run/showcase/
(outside git); the finished videos in samples/real-run/showcase/out/.
"""

import json
import math
import os
import shutil
import subprocess
import sys
import zipfile

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
SHOW = json.load(open(os.path.join(ROOT, "samples", "showcase", "showcase.json"), encoding="utf-8"))
MADE = os.path.join(ROOT, "samples", "real-run", "colab")
WORK = os.path.join(ROOT, "samples", "real-run", "showcase")
HELPER = os.path.join(ROOT, "tools", "ffmpeg", "out", "bin")
PROGRAM = os.path.join(ROOT, "target", "release", "topslate")
ENV = {**os.environ, "TOPSLATE_FFMPEG_DIR": HELPER, "TOPSLATE_KEYCHAIN": "off"}


def unzip(kind):
    z = os.path.join(MADE, f"showcase_{kind}", f"{kind}.zip")
    if not os.path.exists(z):
        sys.exit(f"{z} is missing: run python3 tools/colab/run.py showcase_{kind} first")
    out = os.path.join(WORK, "_" + kind)
    shutil.rmtree(out, ignore_errors=True)
    zipfile.ZipFile(z).extractall(out)
    return out


def seconds(path):
    out = subprocess.run([os.path.join(HELPER, "ffprobe"), "-v", "error", "-show_entries", "format=duration",
                          "-of", "csv=p=0", path], capture_output=True, text=True, check=True).stdout
    return float(out.strip())


def q(text):
    return json.dumps(text, ensure_ascii=False)


def spec(v, lengths, with_footage):
    lines = ["---", f'rfc_id: "RFC-SHOW-{v["id"]}"', 'schema_version: "1.1.0"' if with_footage else 'schema_version: "1.0.0"',
             f'project_id: "proj_{v["id"].replace("-", "_")}"', f"title: {q(v['title'])}", f"topic: {q(v['genre'])}",
             'recipe_ref: "default"', f"creator_thesis: {q(v['thesis'])}",
             "schedule:", '  cron: "0 14 * * 1"', '  timezone: "UTC"', "  max_concurrent_runs: 1",
             "human_approval:", "  require_human_signoff: true", "  status: pending", "  reviewer: null",
             "  approved_at: null", "  approved_spec_sha256: null",
             "render:", "  fps: 30", f'  primary_aspect_ratio: "{v["aspect"]}"', "  secondary_aspect_ratio: null",
             "  target_lufs: -14", "  c2pa_manifest_v2_4: false", "  contains_synthetic_media: true",
             "target_platforms:", "  - youtube", "scenes:"]
    for i, s in enumerate(v["scenes"]):
        sid = f"scene_{i + 1:02d}"
        lines += [f'  - id: "{sid}"', f"    title: {q(s['title'])}", f"    duration_sec: {lengths[sid]}",
                  f'    camera_rig: "{s["camera"]}"', f'    opuscar_style: "{s["style"]}"',
                  f"    narration: {q(s['narration'])}", f"    data_callout: {q(s['callout']) if s['callout'] else 'null'}"]
        if "clip" in s and with_footage:
            lines += ["    footage:", f"      file: {sid}.mp4", "      in: 0", f"      out: {lengths[sid]}"]
    lines += ["---", "", f"# {v['title']}", "", f"{v['genre']}, for {v['for']}. A TopSlate showcase sample; "
              "pictures, voices and clips were made on a free Colab T4 (see samples/showcase/showcase.json).", ""]
    return "\n".join(lines)


def run(*args, cwd):
    """The exit code, and the answer (stdout) when it worked or everything it said when it did not."""
    done = subprocess.run([PROGRAM, *args], cwd=cwd, env=ENV, capture_output=True, text=True)
    return done.returncode, (done.stdout if done.returncode == 0 else done.stdout + done.stderr).strip()


def make(v, voices, pictures, clips):
    home = os.path.join(WORK, v["id"])
    shutil.rmtree(home, ignore_errors=True)
    os.makedirs(home)
    lengths = {}
    for i, s in enumerate(v["scenes"]):
        sid = f"scene_{i + 1:02d}"
        if "clip" in s:
            clip = os.path.join(clips, v["id"], f"{sid}.mp4")
            shutil.copy(clip, os.path.join(home, f"{sid}.mp4"))
            lengths[sid] = math.floor(seconds(clip) * 10) / 10
        else:
            lengths[sid] = round(max(seconds(os.path.join(voices, v["id"], f"{sid}.wav")) + 0.7, 2.5), 1)
    spec_file = os.path.join(home, f"{v['id']}.video.spec.md")
    open(spec_file, "w", encoding="utf-8").write(spec(v, lengths, with_footage=False))
    project = f"{v['id']}.topslate"
    code, said = run("new", project, "--spec", os.path.basename(spec_file), cwd=home)
    if code:
        return {"video": v["id"], "ok": False, "step": "new", "said": said[-600:]}
    for sid in [f"scene_{i + 1:02d}" for i, s in enumerate(v["scenes"]) if "clip" in s]:
        code, said = run("import", project, f"{sid}.mp4", cwd=home)
        if code:
            return {"video": v["id"], "ok": False, "step": "import", "said": said[-600:]}
    open(os.path.join(home, project, "video.spec.md"), "w", encoding="utf-8").write(spec(v, lengths, with_footage=True))
    code, said = run("--json", "run", project, "--offline", "--pictures", os.path.join(pictures, v["id"]),
                     "--voices", os.path.join(voices, v["id"]), "--recogniser", "whisper-small",
                     "--no-music", "--language", v["language"], "--preset", v["preset"], cwd=home)
    if code:
        return {"video": v["id"], "ok": False, "step": "run", "said": said[-900:]}
    done = json.loads(said.splitlines()[-1])
    render = done["renders"][0]
    video = render["video"] if os.path.isabs(render["video"]) else os.path.join(home, render["video"])
    os.makedirs(os.path.join(WORK, "out"), exist_ok=True)
    final = os.path.join(WORK, "out", f"{v['id']}.mp4")
    shutil.copy(video, final)
    return {"video": v["id"], "ok": render.get("passed", False), "file": final, "seconds": round(seconds(final), 1),
            "checks": [f"{c['name']}: {c['detail']}" for c in render["checks"]],
            "spent": done["generate"]["spent"], "captions": dict(done["generate"]["caption_source"]),
            "voice_checks": done["generate"]["voice_checks"]}


def main():
    want = set(sys.argv[1:])
    os.makedirs(WORK, exist_ok=True)
    voices, pictures = unzip("voices"), unzip("pictures")
    chosen = [v for v in SHOW["videos"] if not want or v["id"] in want]
    clips = unzip("clips") if any("clip" in s for v in chosen for s in v["scenes"]) else None
    for v in chosen:
        print(json.dumps(make(v, voices, pictures, clips), ensure_ascii=False), flush=True)


if __name__ == "__main__":
    main()
