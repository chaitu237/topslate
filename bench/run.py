#!/usr/bin/env python3
"""Runs the benchmark tasks against the release `topslate` program and writes a JSON result.

    python3 bench/run.py [--tasks id,id] [--runs N] [--no-build] [--note TEXT]
                         [--project DIR --label TEXT]

Free: it uses the stand-in providers, so nothing is called and nothing is spent. Standard library only.
"""

import argparse
import datetime
import glob
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time

import benchlib

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
STUDIO = os.path.join(ROOT, "target", "release", "topslate")
FFMPEG_DIR = os.path.join(ROOT, "tools", "ffmpeg", "out", "bin")


def sh(*argv):
    out = subprocess.run(argv, capture_output=True, text=True, cwd=ROOT)
    return out.stdout.strip() if out.returncode == 0 else None


def machine_info():
    cores = int(sh("sysctl", "-n", "hw.ncpu") or os.cpu_count() or 1)
    memory = int(sh("sysctl", "-n", "hw.memsize") or 0)
    return {
        "cpu": sh("sysctl", "-n", "machdep.cpu.brand_string") or "unknown",
        "model": sh("sysctl", "-n", "hw.model") or "unknown",
        "cores": cores,
        "memory_gb": round(memory / 2**30),
        "os": "macOS " + (sh("sw_vers", "-productVersion") or "?"),
        "load_1m_start": round(os.getloadavg()[0], 2),
    }


def engine_info():
    dirty = bool(sh("git", "status", "--porcelain", "--", "crates", "data", "tools", "Cargo.lock"))
    helper = sh(os.path.join(FFMPEG_DIR, "ffmpeg"), "-version") or ""
    return {
        "label": "studio (this repository)",
        "commit": sh("git", "rev-parse", "--short", "HEAD"),
        "dirty": dirty,
        "program_bytes": os.path.getsize(STUDIO),
        "helper": helper.splitlines()[0] if helper else "unknown",
    }


def measure(argv, cwd):
    """Runs the program once. Returns its wall time, its own and its helpers' processor time,
    peak memory, page reclaims, exit code and output."""
    env = dict(os.environ, TOPSLATE_FFMPEG_DIR=FFMPEG_DIR, TOPSLATE_KEYCHAIN="off")
    with tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err:
        started = time.monotonic()
        child = subprocess.Popen([STUDIO, *argv], cwd=cwd, env=env, stdout=out, stderr=err)
        _, status, usage = os.wait4(child.pid, 0)
        wall = time.monotonic() - started
        out.seek(0)
        err.seek(0)
        stdout, stderr = out.read().decode("utf-8", "replace"), err.read().decode("utf-8", "replace")
    child.returncode = os.waitstatus_to_exitcode(status)
    # macOS counts the peak in bytes; Linux in kilobytes.
    rss_mb = usage.ru_maxrss / (2**20 if sys.platform == "darwin" else 1024)
    return {
        "wall_s": round(wall, 3), "user_s": round(usage.ru_utime, 3), "sys_s": round(usage.ru_stime, 3),
        "max_rss_mb": round(rss_mb, 1), "page_reclaims": usage.ru_minflt,
        "exit": child.returncode, "stdout": stdout, "stderr": stderr,
    }


def render_figures(stdout):
    """Frames, speed and whether the checks passed, from a --json report."""
    try:
        report = json.loads(stdout)["renders"][0]
    except (ValueError, KeyError, IndexError):
        return {}
    elapsed = report["elapsed"]["secs"] + report["elapsed"]["nanos"] / 1e9
    figures = {"frames": report["frames"], "passed": all(c["passed"] for c in report["checks"])}
    if elapsed > 0:
        figures["fps"] = round(report["frames"] / elapsed, 1)
    return figures


def run_task(task, runs, project_source=None):
    spec_source = os.path.join(ROOT, task["spec"])
    preset = task["preset"]
    results = []
    with tempfile.TemporaryDirectory() as work:
        stem = "bench"
        spec = os.path.join(work, f"{stem}.video.spec.md")
        project = os.path.join(work, f"{stem}.topslate")
        shutil.copy(spec_source, spec)
        if project_source:
            # A finished project with real pictures and voices, copied so the original is untouched.
            shutil.copytree(project_source, project)
            # It may have no kept scene pieces yet (an older project), so render once before measuring.
            warm = measure(["render", f"{stem}.topslate", "--preset", preset, "--json"], work)
            if warm["exit"] != 0:
                raise SystemExit(f"{task['id']}: the warm-up render failed:\n{warm['stderr'][-800:]}")
        build = ["run", f"{stem}.video.spec.md", "--stand-in=priced", "--approve", "1.00", "--preset", preset, "--json"]
        if task["kind"] == "render" and not project_source:
            first = measure(build, work)
            if first["exit"] != 0:
                raise SystemExit(f"{task['id']}: the set-up build failed:\n{first['stderr'][-800:]}")
        for n in range(runs):
            if task["kind"] == "build":
                shutil.rmtree(project, ignore_errors=True)
                run = measure(build, work)
                figures = render_figures(run["stdout"])
            else:
                before = task.get("before_each", "none")
                if before == "clear_segments":
                    shutil.rmtree(os.path.join(project, "cache", "segments"), ignore_errors=True)
                elif before == "edit_camera":
                    path = os.path.join(project, "video.spec.md")
                    with open(path, encoding="utf-8") as f:
                        text = f.read()
                    with open(path, "w", encoding="utf-8") as f:
                        f.write(benchlib.swap_camera(text, n))
                run = measure(["render", f"{stem}.topslate", "--preset", preset, "--json"], work)
                figures = render_figures(run["stdout"])
            if run["exit"] != 0:
                raise SystemExit(f"{task['id']} run {n + 1} failed (exit {run['exit']}):\n{run['stderr'][-800:]}")
            figures = benchlib.speed_figures(figures, "build" if task["kind"] == "build" else task.get("before_each", "none"))
            keep = {k: run[k] for k in ("wall_s", "user_s", "sys_s", "max_rss_mb", "page_reclaims")}
            results.append({**keep, **figures})
            print(f"  {task['id']} run {n + 1}: {keep['wall_s']} s, {keep['max_rss_mb']} MB", flush=True)
    return {"id": task["id"], "title": task["title"], "runs": results, "summary": benchlib.summarize(results)}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--tasks", help="comma-separated task ids; default all")
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--no-build", action="store_true")
    parser.add_argument("--note", default="")
    parser.add_argument("--project", help="a finished project folder to render instead of building the sample with stand-ins")
    parser.add_argument("--label", help="engine label for the table, e.g. when the pictures are real")
    args = parser.parse_args()
    if not args.no_build:
        subprocess.run(["cargo", "build", "--release", "-q", "-p", "topslate-cli"], cwd=ROOT, check=True)
    if not os.path.exists(STUDIO):
        sys.exit("target/release/topslate is missing: run without --no-build")
    tasks = [json.load(open(p, encoding="utf-8")) for p in sorted(glob.glob(os.path.join(HERE, "tasks", "*.json")))]
    if args.tasks:
        wanted = set(args.tasks.split(","))
        tasks = [t for t in tasks if t["id"] in wanted]
        if not tasks:
            sys.exit(f"no task matches {args.tasks}")
    if args.project:
        tasks = [t for t in tasks if t["kind"] == "render"]
        if not args.label:
            sys.exit("--project needs --label, so the table does not mix its rows with the stand-in ones")
    document = {
        "schema": 1, "kind": "measured", "date": datetime.date.today().isoformat(),
        "engine": engine_info(), "machine": machine_info(), "runs_per_task": args.runs, "tasks": [],
    }
    if args.label:
        document["engine"]["label"] = args.label
    if args.note:
        document["note"] = args.note
    print(f"load average at the start: {document['machine']['load_1m_start']} on {document['machine']['cores']} cores")
    for task in tasks:
        print(task["id"], flush=True)
        document["tasks"].append(run_task(task, args.runs, args.project))
    name = f"{document['date']}-{document['engine']['commit']}{'-dirty' if document['engine']['dirty'] else ''}"
    if args.project:
        name += "-real-pictures"
    path, counter = os.path.join(HERE, "results", name + ".json"), 2
    while os.path.exists(path):
        path = os.path.join(HERE, "results", f"{name}-{counter}.json")
        counter += 1
    with open(path, "w", encoding="utf-8") as f:
        json.dump(document, f, indent=2)
        f.write("\n")
    print(f"wrote {os.path.relpath(path, ROOT)}; now run: python3 bench/tables.py")


if __name__ == "__main__":
    main()
