#!/usr/bin/env bash
# Shows where the plan stands and refuses out-of-order work.
#   scripts/plan.sh start    start of a session: next task, unfinished work, uncommitted changes
#   scripts/plan.sh next     the next task to do
#   scripts/plan.sh verify   fails if a task was done while an earlier one is still open
# The ledger is docs/plan/PROGRESS.md: "- [ ]" open, "- [x]" done, "- [!]" waiting for the owner,
# "- [-]" cut by the owner (not built; does not block the tasks after it).
set -euo pipefail
cd "$(dirname "$0")/.."
python3 - "${1:-next}" <<'PY'
import re, sys
mode = sys.argv[1]
tasks = []
for line in open("docs/plan/PROGRESS.md", encoding="utf-8"):
    m = re.match(r"- \[( |x|!|-)\] ([A-N]\d+[a-z]?)\b(.*)", line)
    if m:
        tasks.append((m.group(1), m.group(2), m.group(3).strip()))
if not tasks:
    sys.exit("docs/plan/PROGRESS.md has no tasks")
first_open = next((i for i, t in enumerate(tasks) if t[0] == " "), None)
if mode == "verify":
    bad = [t[1] for i, t in enumerate(tasks) if t[0] == "x" and first_open is not None and i > first_open]
    if bad:
        sys.exit(f"Out of order: {', '.join(bad)} marked done while {tasks[first_open][1]} is still open.")
    done = sum(1 for t in tasks if t[0] == "x")
    print(f"Plan order is fine: {done} of {len(tasks)} tasks done.")
else:
    if mode == "start":
        import subprocess
        text = open("docs/plan/PROGRESS.md", encoding="utf-8").read()
        note = text.split("## In progress", 1)[1].split("\n## ", 1)[0].strip() if "## In progress" in text else ""
        print("In progress:", note or "Nothing.")
        dirty = subprocess.run(["git", "status", "--porcelain", "--", ".", ":!docs/decisions", ":!docs/research", ":!prototype"],
                               capture_output=True, text=True).stdout.strip()
        if dirty:
            print("\nUNCOMMITTED CHANGES in the working tree. Read AGENTS.md, \"Picking up someone else's unfinished work\", first:")
            print(dirty)
        else:
            print("Working tree: clean.")
        print("Last commits:")
        print(subprocess.run(["git", "log", "--oneline", "-5"], capture_output=True, text=True).stdout.strip())
        print()
    waiting = [t[1] for t in tasks if t[0] == "!"]
    if waiting:
        print("Waiting for the owner:", ", ".join(waiting))
    cut = [t[1] for t in tasks if t[0] == "-"]
    if cut:
        print("Cut by the owner:", ", ".join(cut))
    if first_open is None:
        print("Every task is done or waiting for the owner.")
    else:
        t = tasks[first_open]
        print(f"Next task: {t[1]} {t[2]}")
        print("Read its section in docs/plan/MASTER-PLAN.md before touching anything.")
PY
