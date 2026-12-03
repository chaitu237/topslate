#!/usr/bin/env python3
"""Runs one development test on a free Colab GPU through Google's Colab CLI, and keeps its result.

    python3 tools/colab/run.py TEST [--keep-going] [--session NAME]

TEST is a script in tools/colab/tests/ (by name, without .py). Its first lines say what it needs:

    # needs: diffusers ftfy          packages installed on the machine first
    # inputs: samples/real-run/colab/inputs/a.wav    files uploaded to /content first
    # outputs: wan-chai.mp4           files downloaded afterwards
    # timeout: 2400                   seconds the machine may stay silent

The script prints one line `RESULT {json}` with what it measured. That line is appended, with the
date and the machine, to samples/real-run/colab/results.jsonl (outside git), and the outputs are
downloaded to samples/real-run/colab/TEST/. Colab's rules are kept: code runs through `colab exec`
(no SSH), on one account, one machine at a time.
"""

import argparse
import datetime
import json
import os
import re
import shutil
import subprocess
import sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
TESTS = os.path.join(ROOT, "tools", "colab", "tests")
KEEP = os.path.join(ROOT, "samples", "real-run", "colab")


def colab():
    found = shutil.which("colab") or os.path.expanduser("~/.local/bin/colab")
    if not os.path.exists(found):
        sys.exit("The Colab CLI is not installed: uv tool install google-colab-cli")
    return found


def cli(*args, timeout=600, stdin=None):
    return subprocess.run([colab(), *args], input=stdin, capture_output=True, text=True, timeout=timeout)


def header(path):
    """The `# key: value` lines at the top of a test script."""
    meta = {"needs": [], "inputs": [], "outputs": [], "timeout": 1800}
    for line in open(path, encoding="utf-8"):
        m = re.match(r"#\s*(needs|inputs|outputs|timeout):\s*(.*)", line)
        if not m:
            if line.strip() and not line.startswith("#"):
                break
            continue
        key, value = m.group(1), m.group(2).split()
        meta[key] = int(value[0]) if key == "timeout" else value
    return meta


def ensure_session(name):
    status = cli("status", "-s", name, timeout=60)
    if "Hardware: T4" in status.stdout and "Status:" in status.stdout:
        return status.stdout.strip().splitlines()[0]
    made = cli("new", "-s", name, "--gpu", "T4", timeout=600)
    if made.returncode != 0:
        sys.exit(f"No T4 machine was given: {made.stderr.strip() or made.stdout.strip()}")
    return cli("status", "-s", name, timeout=60).stdout.strip().splitlines()[0]


def retry(what, args, timeout, tries=3):
    for _ in range(tries):
        done = cli(*args, timeout=timeout)
        if done.returncode == 0:
            return done
    sys.exit(f"{what} failed {tries} times: {done.stderr.strip()[-400:]}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("test")
    ap.add_argument("--session", default="topslate")
    a = ap.parse_args()
    script = os.path.join(TESTS, a.test + ".py")
    if not os.path.exists(script):
        sys.exit(f"No test called {a.test}; the tests are: {', '.join(sorted(f[:-3] for f in os.listdir(TESTS) if f.endswith('.py')))}")
    meta = header(script)
    machine = ensure_session(a.session)
    print(f"[run] {machine}", flush=True)
    if meta["needs"]:
        print(f"[run] installing {' '.join(meta['needs'])}", flush=True)
        retry("Installing", ["install", "-s", a.session, *meta["needs"]], timeout=1200)
    for local in meta["inputs"]:
        path = os.path.join(ROOT, local)
        if not os.path.exists(path):
            sys.exit(f"The input {local} is missing; tools/colab/README.md says how it is made.")
        retry("Uploading", ["upload", "-s", a.session, path, "/content/" + os.path.basename(path)], timeout=600)
    # A fresh Python process for every test: models a test leaves on the GPU never crowd the next.
    retry("Restarting the kernel", ["restart-kernel", "-s", a.session], timeout=300)
    print(f"[run] running {a.test} (silent for up to {meta['timeout']} s)", flush=True)
    code = open(script, encoding="utf-8").read()
    try:
        ran = cli("exec", "-s", a.session, "--timeout", str(meta["timeout"]), timeout=meta["timeout"] + 900, stdin=code)
        said = ran.stdout + ran.stderr
    except subprocess.TimeoutExpired as late:
        # Keep what the machine printed before the time ran out, so a stall shows where it happened.
        said = "".join(x.decode() if isinstance(x, bytes) else (x or "") for x in (late.stdout, late.stderr))
        said += f"\n[run] no answer within {meta['timeout'] + 900} s\n"
    results = [json.loads(m) for m in re.findall(r"^RESULT (\{.*\})\s*$", said, flags=re.M)]
    out_dir = os.path.join(KEEP, a.test)
    os.makedirs(out_dir, exist_ok=True)
    open(os.path.join(out_dir, "output.txt"), "w", encoding="utf-8").write(said)
    for remote in meta["outputs"]:
        got = cli("download", "-s", a.session, "/content/" + remote, os.path.join(out_dir, remote), timeout=600)
        print(f"[run] {'downloaded' if got.returncode == 0 else 'missing'}: {remote}", flush=True)
    when = datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds")
    with open(os.path.join(KEEP, "results.jsonl"), "a", encoding="utf-8") as f:
        for r in results:
            f.write(json.dumps({"test": a.test, "when": when, "machine": machine, **r}, ensure_ascii=False) + "\n")
    for r in results:
        print("[result] " + json.dumps(r, ensure_ascii=False), flush=True)
    if not results:
        tail = "\n".join(said.strip().splitlines()[-15:])
        sys.exit(f"[run] {a.test} gave no result. The last lines it printed:\n{tail}")


if __name__ == "__main__":
    main()
