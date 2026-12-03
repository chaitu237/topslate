#!/usr/bin/env bash
# Golden cases: the behaviours this product must never lose.
# Free to run: stand-in providers at real prices, nothing is called or spent.
# Every case prints PASS or FAIL; the script exits non-zero if any case fails.
# See docs/plan/MASTER-PLAN.md, section "Golden cases".
set -uo pipefail
cd "$(dirname "$0")/.."
ROOT=$PWD
export TOPSLATE_FFMPEG_DIR="$ROOT/tools/ffmpeg/out/bin"

echo "building the release program..."
cargo build --release -q -p topslate-cli || { echo "FAIL: the program does not build"; exit 1; }
STUDIO="$ROOT/target/release/topslate"
cargo build --release -q -p topslate-cli --example agent_golden || { echo "FAIL: the agent task runner does not build"; exit 1; }
cargo build --release -q -p topslate-app --example preview_bench || { echo "FAIL: the preview measurement does not build"; exit 1; }
cargo build --release -q -p topslate-api --example api_golden || { echo "FAIL: the api measurement does not build"; exit 1; }
cargo build --release -q -p topslate-app --features window --bin topslate-app || { echo "FAIL: the desktop app does not build"; exit 1; }
export ROOT AGENT_GOLDEN="$ROOT/target/release/examples/agent_golden" PREVIEW_BENCH="$ROOT/target/release/examples/preview_bench" API_GOLDEN="$ROOT/target/release/examples/api_golden" TOPSLATE_APP="$ROOT/target/release/topslate-app"

WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
cp samples/batteries-80s.video.spec.md "$WORK/g.video.spec.md"
cd "$WORK"

python3 - "$STUDIO" <<'PY'
import json, subprocess, sys, time, re, os
studio = sys.argv[1]
fails = []
def run(*args):
    p = subprocess.run([studio, *args], capture_output=True, text=True)
    return p.returncode, p.stdout, p.stderr
def case(name, ok, detail=""):
    print(("PASS  " if ok else "FAIL  ") + name + (("  [" + detail + "]") if detail else ""))
    if not ok: fails.append(name)
COMMON = ["--stand-in=priced", "--preset", "landscape-1080"]
SPEC, PROJ = "g.video.spec.md", "g.topslate"

# G1. Nothing is spent without permission.
rc, out, err = run("run", SPEC, *COMMON)
case("G1 a paid run without --approve stops and names the price",
     "This would spend" in (out + err) and not os.path.exists(f"{PROJ}/renders/g.landscape-1080.mp4"),
     (out + err).strip().splitlines()[0][:80] if (out + err).strip() else "no output")

# G2. The estimate equals the bill, and the video passes every check.
t0 = time.time()
rc, out, err = run("run", SPEC, *COMMON, "--approve", "1.00", "--json")
build_s = time.time() - t0
d = json.loads(out) if rc == 0 else {}
est = d.get("estimate", {}).get("total"); spent = d.get("generate", {}).get("spent")
case("G2a the estimate equals what is spent (12 scenes: $0.7808)", rc == 0 and est == spent == 780800, f"estimate {est}, spent {spent}")
r = (d.get("renders") or [{}])[0]
case("G2b the video passes its own checks (streams, size, length, loudness)",
     bool(r) and all(c["passed"] for c in r.get("checks", [])),
     "; ".join(c["name"] + ("" if c["passed"] else " FAILED") for c in r.get("checks", [])))
case("G2c 37 jobs made, none reused, none failed",
     d.get("generate", {}).get("made") == 37 and d.get("generate", {}).get("reused") == 0 and not d.get("generate", {}).get("failed"))

# G3. Running again costs nothing.
rc, out, err = run("run", PROJ, *COMMON, "--json")
d = json.loads(out) if rc == 0 else {}
case("G3 a second run makes nothing and spends nothing",
     rc == 0 and d["generate"]["made"] == 0 and d["generate"]["spent"] == 0 and d["generate"]["reused"] == 37)

# G4. A hand edit is priced before it is paid for, and only that scene is remade.
spec_path = f"{PROJ}/video.spec.md"
text = open(spec_path).read()
old = "Dense ceramic and sulfide separators are designed to block those spikes."
assert text.count(old) == 1, "the sample sentence moved; update scripts/golden.sh"
open(spec_path, "w").write(text.replace(old, "Dense ceramic and sulfide separators are built to stop those spikes."))
rc, out, err = run("estimate", PROJ, "--stand-in=priced", "--json")
e = json.loads(out) if rc == 0 else {}
est = (e.get("estimate") or e).get("total")
case("G4a after a hand edit the estimate shows the new cost ($0.0584)", est == 58400, f"estimate {est}")
rc, out, err = run("render", PROJ, "--preset", "landscape-1080")
case("G4b rendering with the old voice is refused", rc != 0 and "narration changed" in (out + err))
rc, out, err = run("run", PROJ, *COMMON)
case("G4c the edited run also stops without --approve", "This would spend" in (out + err))
t0 = time.time()
rc, out, err = run("run", PROJ, *COMMON, "--approve", "0.06", "--json")
edit_s = time.time() - t0
d = json.loads(out) if rc == 0 else {}
g = d.get("generate", {})
case("G4d one reworded line remakes 3 things, reuses 34, spends exactly the estimate",
     rc == 0 and g.get("made") == 3 and g.get("reused") == 34 and g.get("spent") == 58400,
     f"made {g.get('made')}, reused {g.get('reused')}, spent {g.get('spent')}")
case("G4e the hand edit is still in the spec file",
     "built to stop those spikes" in open(spec_path).read())

# G7. A camera move is drawn by the renderer: changing it buys nothing.
text = open(spec_path).read()
assert "camera_rig: push_in_35mm" in text, "the sample's camera names moved; update scripts/golden.sh"
open(spec_path, "w").write(text.replace("camera_rig: push_in_35mm", "camera_rig: low_angle_24mm", 1))
rc, out, err = run("run", PROJ, *COMMON, "--json")
d7 = json.loads(out) if rc == 0 else {}
case("G7 a camera change makes nothing and spends nothing",
     rc == 0 and d7.get("generate", {}).get("made") == 0 and d7.get("generate", {}).get("spent") == 0,
     f"made {d7.get('generate', {}).get('made')}, spent {d7.get('generate', {}).get('spent')}")

# G6. A project remembers how it was made: a retry with no flags changes nothing.
import shutil
shutil.copy(SPEC, "m.video.spec.md")
rc, out, err = run("run", "m.video.spec.md", *COMMON, "--approve", "1.00", "--image-size", "1k", "--no-music", "--json")
first = json.loads(out) if rc == 0 else {}
rc, out, err = run("run", "m.topslate", *COMMON, "--json")
again = json.loads(out) if rc == 0 else {}
case("G6 a retry with no flags makes nothing and spends nothing",
     first.get("generate", {}).get("made", 0) > 0 and again.get("generate", {}).get("made") == 0
     and again.get("generate", {}).get("spent") == 0 and "1k" in err,
     f"first made {first.get('generate', {}).get('made')}, retry made {again.get('generate', {}).get('made')}")

# A3. Reading time counts visible characters, not code points (Devanagari marks do not inflate it).
# At the calibrated 15 a second (F10, 2026-11-15) the line's 67 visible characters need 4.5 s; its
# 92 code points would need 6.1 s. So 5.0 s must be fine and 4.0 s too fast. (Before F10, at 23.5 a
# second, the same test used 3.0 s and 2.0 s.)
hindi = "सॉलिड-स्टेट बैटरी में तरल की जगह ठोस पदार्थ की एक पतली परत होती है और यह ज़्यादा सुरक्षित है"
en_line = "Every lithium-ion battery today moves its ions through a flammable liquid."
hi_spec = open(SPEC).read()
assert hi_spec.count(en_line) == 1, "the sample's first line moved; update scripts/golden.sh"
hi_spec_3s = hi_spec.replace(en_line, hindi, 1).replace("duration_sec: 6.0", "duration_sec: 5.0", 1)
open("hi.video.spec.md", "w").write(hi_spec_3s)
rc_new, out_new, err_new = run("new", "hi.topslate", "--spec", "hi.video.spec.md")
rc_s1, out_s1, _ = run("status", "hi.topslate", "--json")
s1 = json.loads(out_s1) if rc_s1 == 0 else {}
fast_3s = [p for p in s1.get("problems", []) if p.get("kind") == "narration_too_fast" and p.get("scene") == "scene_01"]
open("hi2.video.spec.md", "w").write(hi_spec_3s.replace("duration_sec: 5.0", "duration_sec: 4.0", 1))
rc_new2, _, _ = run("new", "hi2.topslate", "--spec", "hi2.video.spec.md")
rc_s2, out_s2, _ = run("status", "hi2.topslate", "--json")
s2 = json.loads(out_s2) if rc_s2 == 0 else {}
fast_2s = [p for p in s2.get("problems", []) if p.get("kind") == "narration_too_fast" and p.get("scene") == "scene_01"]
case("A3 Hindi reading time counts visible characters, not code points",
     rc_new == 0 and rc_new2 == 0 and rc_s1 == 0 and rc_s2 == 0 and not fast_3s and len(fast_2s) == 1,
     f"at 5.0s fast={len(fast_3s)}, at 4.0s fast={len(fast_2s)}")

# G5. Speed and memory (reported; the limits are generous because machines differ).
# Measured on a render that starts with no kept scene pieces (changed 2026-11-13 with the
# owner's yes, after B3): earlier cases leave pieces behind, and a mostly cached render
# would pass however slow the renderer is.
import shutil
shutil.rmtree(f"{PROJ}/cache/segments", ignore_errors=True)
rc, out, err = run("render", PROJ, "--preset", "landscape-1080", "--json")
r = (json.loads(out).get("renders") or [{}])[0] if rc == 0 else {}
secs = r.get("elapsed", {}).get("secs", 0) + r.get("elapsed", {}).get("nanos", 0) / 1e9
fps = r.get("frames", 0) / secs if secs else 0
case("G5 render speed is at least 60 frames a second", fps >= 60, f"{fps:.0f} fps, {r.get('frames')} frames in {secs:.1f} s")

# G8. Changing one scene draws only that scene (B3): the re-render takes a fraction of the cold render
# above, which this case follows. The limit is generous on purpose, because machines differ.
text = open(spec_path).read()
first_rig = re.search(r"camera_rig: (\w+)", text)
assert first_rig, "the sample's camera lines moved; update scripts/golden.sh"
other = "closeup_85mm" if first_rig.group(1) != "closeup_85mm" else "ots_50mm"
open(spec_path, "w").write(text[:first_rig.start(1)] + other + text[first_rig.end(1):])
t0 = time.time()
rc, out, err = run("render", PROJ, "--preset", "landscape-1080", "--json")
g8_s = time.time() - t0
r8 = (json.loads(out).get("renders") or [{}])[0] if rc == 0 else {}
case("G8 a re-render after changing one scene takes at most 6 s and passes its checks",
     rc == 0 and bool(r8) and all(c["passed"] for c in r8.get("checks", [])) and g8_s <= 6.0,
     f"{g8_s:.1f} s")
print(f"info  stand-in build {build_s:.1f} s; stand-in edit {edit_s:.1f} s")

# E1. The desktop app's preview feeds frames fast enough (E1a): ten seconds of the seed project at
# 960x540, at least 48 frames a second (twice real time) and no frame slower than 41 ms (one frame
# at 24 a second). The limits are generous on purpose, because machines differ.
p = subprocess.run([os.environ["PREVIEW_BENCH"]], capture_output=True, text=True)
try:
    bench = json.loads(p.stdout.strip().splitlines()[-1])
except Exception:
    bench = {}
case("E1 the preview draws 960x540 at least twice as fast as real time, no frame over 41 ms",
     p.returncode == 0 and bench.get("rate", 0) >= 48 and bench.get("slowest_ms", 1e9) <= 41,
     f"{bench.get('rate', 0):.0f} frames a second, slowest {bench.get('slowest_ms', 0):.1f} ms, {bench.get('threads')} threads")

# E1b. The desktop window plays the preview for ten seconds in a real web view: nearly every frame
# due is shown, almost none late, and the pixels on the canvas are the program's own frame, byte
# for byte, at four points. (It needs a Mac with a window server; it is a measurement of the whole
# path, window included.) The limits are generous on purpose, because machines differ.
try:
    p = subprocess.run([os.environ["TOPSLATE_APP"], "--measure"], capture_output=True, text=True, timeout=90,
                       env={**os.environ, "TOPSLATE_KEYCHAIN": "off"})
    lines = [json.loads(l) for l in p.stdout.splitlines() if l.startswith("{")]
except Exception as e:
    p, lines = None, []
played = next((l for l in lines if "shown" in l), {})
pixels = [l.get("pixels_match") for l in lines if "pixels_match" in l]
case("E1b the window shows at least 95% of the frames due, at most 2 late, none over 41 ms to fetch",
     bool(played) and played["shown"] >= 0.95 * played["due"] and played["late"] <= 2 and played["slowest_ms"] <= 41,
     f"shown {played.get('shown')} of {played.get('due')}, late {played.get('late')}, slowest {played.get('slowest_ms', 0):.0f} ms")
case("E1b the sound plays by itself and keeps step with the picture: drift at most 40 ms, never more than 2 frames apart",
     played.get("sound") == "playing" and played.get("sound_drift_ms") is not None
     and abs(played["sound_drift_ms"]) <= 40 and played.get("worst_gap_frames", 99) <= 2,
     f"sound {played.get('sound')}, drift {played.get('sound_drift_ms')} ms, worst gap {played.get('worst_gap_frames')} frames")
case("E1b the pixels in the window are the program's frame, byte for byte, at four points",
     len(pixels) == 4 and all(pixels), f"{pixels}")
app_size = os.path.getsize(os.environ["TOPSLATE_APP"])
case("E1b the desktop app is at most 17 MB (the measured 14.1 MB plus 20%)", app_size <= 17_000_000, f"{app_size / 1e6:.2f} MB")

# E2. The desktop app's one door stops a spend nobody approved (E2): a priced generate with no
# approval comes back as "needs a yes" with its price, and no job was made.
p = subprocess.run([os.environ["API_GOLDEN"], studio, os.path.join(os.environ["ROOT"], "samples/batteries-80s.video.spec.md")],
                   capture_output=True, text=True, env={**os.environ, "TOPSLATE_KEYCHAIN": "off"})
try:
    door = json.loads(p.stdout.strip().splitlines()[-1])
except Exception:
    door = {}
case("E2 the app's door refuses an unapproved spend, shows the price, and makes nothing",
     p.returncode == 0 and door.get("needs_yes") is True and door.get("estimate_micros", 0) > 0 and door.get("jobs_after") == 0,
     f"{ {k: door.get(k) for k in ('needs_yes', 'estimate_micros', 'jobs_after')} }")
# E18. The app's door writes a project in two sizes through the program's own render: each file is
# written with its caption files and passes every check the command line makes.
exported = door.get("export", [])
case("E18 the app's door exports two sizes, each with its captions and every check passed",
     [e.get("size") for e in exported] == ["draft-360", "draft-360-vertical"]
     and all(e.get("passed") is True and e.get("checks", 0) >= 4 and e.get("bytes", 0) > 0 and e.get("captions") == 2 for e in exported),
     f"{exported}")

# E6. Every screen of the desktop app can be used by keyboard and read by a screen reader: each has
# one heading, one main area, a labelled navigation, no control without a name, and the settings
# screen gets its health answers. Run in the real web view with a fresh app folder and the Keychain
# off, so the welcome screen shows and no key is read.
import tempfile
# The audit has its own projects folder, so it never reads (or depends on) a person's own projects.
audit_root = tempfile.mkdtemp()
env = {**os.environ, "TOPSLATE_KEYCHAIN": "off", "TOPSLATE_PROGRAM": studio,
       "TOPSLATE_APP_DATA": os.path.join(tempfile.mkdtemp(), "app"), "TOPSLATE_PROJECTS": audit_root}
# A real project for the Studio and Generate to be checked on: a free draft, its free video, and one
# picture made with `topslate make`, all with the stand-ins (nothing spent, nothing sent).
check_dir = os.path.join(audit_root, "audit.topslate")
quiet = dict(capture_output=True, text=True, env={**os.environ, "TOPSLATE_KEYCHAIN": "off"})
for step in (["new", check_dir, "--title", "Chai", "--thesis", "Chai is made at dawn. The stall opens at six."],
             ["draft", check_dir],
             ["run", check_dir, "--stand-in", "--preset", "draft-360"],
             ["make", check_dir, "picture", "--prompt", "A clay cup of chai", "--stand-in"]):
    subprocess.run([studio] + step, **quiet)
env["TOPSLATE_CHECK_PROJECT"] = check_dir
# A second project whose run stopped part-way with priced stand-ins (killed after its first piece, as a
# crash would), so the Queue shows an unfinished run with its price and the box the amount is typed in.
stopped_dir = os.path.join(audit_root, "stopped.topslate")
for step in (["new", stopped_dir, "--title", "Rain", "--thesis", "It rains at noon. The stall stays open. Who comes in?"],
             ["draft", stopped_dir]):
    subprocess.run([studio] + step, **quiet)
child = subprocess.Popen([studio, "generate", stopped_dir, "--stand-in=priced", "--approve", "1"],
                         stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True,
                         env={**os.environ, "TOPSLATE_KEYCHAIN": "off"})
for line in child.stderr:
    if line.startswith("job done"):
        break
child.kill()
child.wait()
try:
    p = subprocess.run([os.environ["TOPSLATE_APP"], "--check-screens"], capture_output=True, text=True, timeout=120, env=env)
    audit_all = next((json.loads(l) for l in p.stdout.splitlines() if l.startswith("{") and "screens" in l), {})
    audit = audit_all.get("screens", {})
except Exception:
    audit_all, audit = {}, {}
palette = audit_all.get("palette", {})
# The product's name, as the app shows it (a placeholder model is "made by" the product).
import tomllib
with open(os.path.join(os.environ["ROOT"], "brand.toml"), "rb") as f:
    BRAND = tomllib.load(f)["display_name"]
def screen_ok(name, names):
    a = audit.get(name, {})
    return (a.get("h1") == 1 and a.get("main") == 1 and a.get("nav") == 1 and a.get("unnamed") == []
            and all(n in a.get("names", []) for n in names) and a.get("focus_style") is True)
case("E6 every screen (Queue and the Export panel included) has a heading, a main area, a labelled nav and no unnamed control",
     all(screen_ok(n, ns) for n, ns in [("home", ["Describe your video", "Create", "Idea to a finished video", "Tall 9:16", "AI writer (priced)", "Hindi", "Gemini (priced)"]),
                                          ("welcome", ["Gemini key", "Keep the key", "Try it with no key"]),
                                          ("studio", ["Play", "Position in the video", "Scenes", "Split at playhead", "Shorter", "Delete scene", "Export"]),
                                          # The Export panel, opened from the Studio (E18): its sizes, copying, the hand-off.
                                          ("studio-export", ["landscape-1080 · 1920×1080", "sharechat-vertical · 1080×1920", "Copy without redrawing, where the footage allows", "Write the video", "Hand off to another editor", "Close"]),
                                          ("generate", ["Picture", "Describe the picture", f"Placeholder {BRAND} · Free", "Show in Finder"]),
                                          ("models", ["All", "Pictures", "Video", "Check Placeholder", "Check Gemini"]),
                                          ("settings", ["Check again", "Gemini key"]),
                                          ("queue", ["Check again", "Continue"])])
     # The unfinished run's box is named by the price to type, so a screen reader says what to type.
     and any(re.fullmatch(r"Type \$[0-9]+\.[0-9]+ to approve it", n) for n in audit.get("queue", {}).get("names", []))
     # The Export panel opens as a dialog from the Studio and closes again.
     and audit.get("studio-export", {}).get("dialog") is True and audit.get("studio-export", {}).get("closed") is True,
     f"{ {k: (v.get('interactive'), v.get('unnamed')) for k, v in audit.items()} }")
case("E6 the settings screen shows the health checks in words (not still waiting)",
     audit.get("settings", {}).get("settled_ms", 99999) < 15000 and audit.get("settings", {}).get("text", 0) > 600,
     f"settled in {audit.get('settings', {}).get('settled_ms')} ms, {audit.get('settings', {}).get('text')} characters")

# E15. Milestone M1: from an idea to a finished stand-in video with no key, by the program's own steps
# (the ones Home runs: new, draft, run with the placeholders). This times the program; a person's
# reading and typing come on top, so the bar is the milestone's five minutes less a generous margin.
import time
m1_dir = os.path.join(tempfile.mkdtemp(), "m1.topslate")
m1_env = {**os.environ, "TOPSLATE_KEYCHAIN": "off"}
began = time.time()
m1_steps = [subprocess.run([studio] + step, capture_output=True, text=True, env=m1_env) for step in (
    ["new", m1_dir, "--title", "Chai", "--thesis", "Chai is made at dawn. The stall opens at six. Who comes first?", "--shape", "9:16"],
    ["draft", m1_dir],
    ["--json", "run", m1_dir, "--stand-in", "--preset", "draft-360-vertical"])]
m1_seconds = time.time() - began
case("E15 an idea becomes a finished stand-in video with no key in under 2 minutes of program time (M1 allows 5 in all)",
     all(p.returncode == 0 for p in m1_steps) and m1_seconds < 120, f"{m1_seconds:.1f} s")

# E16a and E16c. The timeline of the Studio, measured in the real web view (E1's method): a made-up
# project of N scenes (a scene, a voice, five heard words and a music block each), the playhead moved every frame with the
# scene messages playback sends, then the timeline zoomed 1x to 8x and scrolled. Milestone M2: 200 clips
# play and zoom at 60 frames a second. Since E16c the timeline paints narrow blocks and makes elements
# only of the wide ones in view, so 2000 scenes are held to the same line.
def timeline_run(n):
    try:
        p = subprocess.run([os.environ["TOPSLATE_APP"], f"--measure-timeline={n}"], capture_output=True,
                           text=True, timeout=120, env={**os.environ, "TOPSLATE_KEYCHAIN": "off"})
        line = next((l for l in p.stdout.splitlines() if l.startswith("{")), "{}")
        return json.loads(line).get("timeline", {})
    except Exception:
        return {}
def smooth(part):
    frames = part.get("frames", 0)
    return frames > 0 and part.get("p95_ms", 999) <= 20 and part.get("missed", frames) <= frames * 0.05
t200 = timeline_run(200)
case("E16a the Studio timeline plays at 60 frames a second with 200 scenes (1401 blocks, captions included)",
     smooth(t200.get("playhead", {})), f"{t200.get('playhead')}")
case("E16c the Studio timeline zooms and scrolls at 60 frames a second with 200 scenes (M2)",
     smooth(t200.get("zoom", {})), f"{t200.get('zoom')}")
t2000 = timeline_run(2000)
case("E16c with 2000 scenes (14001 blocks, captions included) it still plays, zooms and scrolls at 60 frames a second",
     smooth(t2000.get("playhead", {})) and smooth(t2000.get("zoom", {})),
     f"playback {t2000.get('playhead')}; zoom {t2000.get('zoom')}")

# E10. The shell (rail and top bar) is on every screen with our own icons, none missing, and the
# command palette (Cmd-K) opens, takes the focus, has labelled options, moves with the arrow keys and
# closes with Escape.
case("E10 every screen has the rail, the top bar and our own icons, none of them missing",
     bool(audit) and all(a.get("nav") == 1 and a.get("header") == 1 and a.get("icons", 0) >= 5 and a.get("icons_missing") == []
                         for a in audit.values()),
     f"{ {k: (v.get('icons'), v.get('icons_missing')) for k, v in audit.items()} }")
case("E10 the command palette opens, takes the focus, has options, moves with the arrows and closes",
     palette.get("open") is True and palette.get("focused") is True and len(palette.get("options", [])) >= 2
     and palette.get("first_selected") is True and palette.get("moved") is True and palette.get("closed") is True
     and bool(palette.get("label")),
     f"{palette}")

# GS10. The program stays small enough to hand to someone: at most 25 MB.
size = os.path.getsize(studio)
case("GS10 the release program is at most 25 MB", size <= 25_000_000, f"{size / 1e6:.2f} MB")

# F1. Sidecars: the stand-in sidecar (this program, run as a separate process) is the voice and the
# recogniser of a whole run. At real prices for the rest, speech and word timings cost nothing.
shutil.copy(SPEC, "s.video.spec.md")
SIDE = ["--voice-provider", "stand-in-voice", "--recogniser", "stand-in-recogniser"]
rc, out, err = run("run", "s.video.spec.md", *COMMON, *SIDE, "--approve", "1.00", "--json")
ds = json.loads(out) if rc == 0 else {}
lines = {l["kind"]: l["cost"] for l in ds.get("estimate", {}).get("lines", [])}
rs = (ds.get("renders") or [{}])[0]
case("F1 a run with stand-in sidecars makes a video; the voices and word timings cost nothing",
     rc == 0 and lines.get("speech", 0) == 0 and lines.get("transcribe", 0) == 0 and lines.get("image", 0) > 0
     and ds.get("estimate", {}).get("total") == ds.get("generate", {}).get("spent")
     and not ds.get("generate", {}).get("failed") and bool(rs) and all(c["passed"] for c in rs.get("checks", [])),
     f"estimate {ds.get('estimate', {}).get('total')}, spent {ds.get('generate', {}).get('spent')}, speech {lines.get('speech', 0)}" if rc == 0 else (err.strip().splitlines() or ["no output"])[-1][:140])

# F9. An offline run with stand-in sidecars opens no connection and spends nothing. The network is
# denied by macOS's own sandbox, so a connection could not be opened even if the program tried.
shutil.copy(SPEC, "o.video.spec.md")
p = subprocess.run(["/usr/bin/sandbox-exec", "-p", "(version 1)(allow default)(deny network*)", studio,
                    "run", "o.video.spec.md", "--offline", "--stand-in", "--voice-provider", "stand-in-voice",
                    "--recogniser", "stand-in-recogniser", "--no-music", "--preset", "landscape-1080", "--json"],
                   capture_output=True, text=True)
do = json.loads(p.stdout) if p.returncode == 0 else {}
ro = (do.get("renders") or [{}])[0]
# The same run without the local pieces would need the cloud: refused, with nothing made.
shutil.copy(SPEC, "o2.video.spec.md")
refused = subprocess.run(["/usr/bin/sandbox-exec", "-p", "(version 1)(allow default)(deny network*)", studio,
                          "run", "o2.video.spec.md", "--offline", "--preset", "landscape-1080"],
                         capture_output=True, text=True)
case("F9 an offline run with stand-in sidecars opens no connection and spends nothing",
     p.returncode == 0 and do.get("generate", {}).get("spent") == 0 and not do.get("generate", {}).get("failed")
     and bool(ro) and all(c["passed"] for c in ro.get("checks", [])) and refused.returncode == 2,
     f"spent {do.get('generate', {}).get('spent')}; a cloud run refused with exit {refused.returncode}" if p.returncode == 0 else (p.stderr.strip().splitlines() or ["no output"])[-1][:140])

# D3. A scene that is a clip of the creator's own video: drawn from the video's frames, at least
# in real time at 1080p (24 frames of video made each second), and the file passes its checks.
# The video is made here by the media helper (a moving test card with a tone), so nothing is
# needed that the repository does not hold.
ffmpeg = os.path.join(os.environ["TOPSLATE_FFMPEG_DIR"], "ffmpeg")
made = subprocess.run([ffmpeg, "-v", "error", "-y", "-f", "lavfi", "-i", "testsrc2=size=1920x1080:rate=24:duration=10",
                       "-f", "lavfi", "-i", "sine=frequency=440:sample_rate=48000:duration=10",
                       "-vf", "format=yuv420p", "-c:v", "h264_videotoolbox", "-b:v", "8M", "-c:a", "aac_at",
                       "-f", "mp4", "d3-talk.mp4"], capture_output=True, text=True)
d3_spec = open(os.path.join(os.environ["ROOT"], "spec/examples/minimal.video.spec.md")).read()
open("d3.video.spec.md", "w").write(d3_spec)
rc_n, _, _ = run("new", "d3.topslate", "--spec", "d3.video.spec.md")
rc_i, _, err_i = run("import", "d3.topslate", "d3-talk.mp4")
clip = d3_spec.replace('schema_version: "1.0.0"', 'schema_version: "1.1.0"')
narration = re.search(r'    narration: "[^"]*"\n', clip)
assert narration and "    data_callout: null\n" in clip, "the minimal example moved; update scripts/golden.sh"
clip = clip.replace(narration.group(0), '    narration: ""\n')
clip = clip.replace("    data_callout: null\n",
                    "    data_callout: null\n    footage:\n      file: d3-talk.mp4\n      in: 1\n      out: 9\n")
open("d3.topslate/video.spec.md", "w").write(clip)
rc, out, err = run("render", "d3.topslate", "--preset", "landscape-1080", "--json")
r = (json.loads(out).get("renders") or [{}])[0] if rc == 0 else {}
secs = r.get("elapsed", {}).get("secs", 0) + r.get("elapsed", {}).get("nanos", 0) / 1e9
fps = r.get("frames", 0) / secs if secs else 0
case("D3 a footage scene renders at least in real time and passes its checks",
     made.returncode == 0 and rc_n == 0 and rc_i == 0 and rc == 0 and r.get("frames") == 192
     and all(c["passed"] for c in r.get("checks", [])) and fps >= 24,
     f"{fps:.0f} fps, {r.get('frames')} frames in {secs:.1f} s" if rc == 0 else ((err or err_i).strip().splitlines() or ["no output"])[-1][:160])

# I6. The agent golden tasks (bench/agent/): a scripted model drives the real program with stand-ins.
# Each task file says what must hold; the runner prints a report and exits 0 only if it all does.
import glob, tempfile
for task in sorted(glob.glob(os.path.join(os.environ["ROOT"], "bench/agent/tasks/*.json"))):
    name = os.path.basename(task)[:-5]
    work = tempfile.mkdtemp(prefix="agent-", dir=".")
    p = subprocess.run([os.environ["AGENT_GOLDEN"], "--topslate", studio, "--task", task, "--work", work,
                        "--root", os.environ["ROOT"]], capture_output=True, text=True)
    try:
        report = json.loads(p.stdout)
    except ValueError:
        report = {"failures": [p.stderr.strip()[:120] or "no report"], "outcomes": []}
    case(f"I6 agent task {name}", p.returncode == 0 and report.get("passed") is True,
         ", ".join(report.get("outcomes", [])) if p.returncode == 0 else "; ".join(report.get("failures", []))[:160])

print()
print("GOLDEN: all cases passed." if not fails else f"GOLDEN: {len(fails)} case(s) FAILED: " + "; ".join(fails))
sys.exit(1 if fails else 0)
PY
