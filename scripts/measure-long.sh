#!/usr/bin/env bash
# Measures a ten-minute stand-in run against the design's targets (8.1, 8.6):
#   - peak memory of the tool plus its helper processes stays under 1.5 GB
#   - each 1080p export runs faster than real time
#   - both exports pass their own checks
# Writes a project into a scratch folder, so nothing in the repository changes.
set -euo pipefail
cd "$(dirname "$0")/.."

export TOPSLATE_FFMPEG_DIR="${TOPSLATE_FFMPEG_DIR:-$PWD/tools/ffmpeg/out/bin}"
LIMIT_MB="${MEMORY_LIMIT_MB:-1536}"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/studio-long.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT

python3 tools/samples/make_long_spec.py "$WORK/ten-minutes.video.spec.md"
cargo build --release -q -p topslate-cli
BIN="target/release/topslate"

# Total resident memory, in kilobytes, of a process and everything it started.
tree_rss() {
    ps -axo pid=,ppid=,rss= | awk -v root="$1" '
        { ppid[$1] = $2; rss[$1] = $3 }
        END {
            total = 0
            for (p in rss) {
                q = p
                while (q != "" && q != 0) { if (q == root) { total += rss[p]; break }; q = ppid[q] }
            }
            print total
        }'
}

TOPSLATE_KEYCHAIN=off "$BIN" run "$WORK/ten-minutes.video.spec.md" --stand-in --json \
    > "$WORK/result.json" 2> "$WORK/progress.log" &
PID=$!
START=$(date +%s)
PEAK=0
while kill -0 "$PID" 2>/dev/null; do
    NOW=$(tree_rss "$PID")
    [ "$NOW" -gt "$PEAK" ] && PEAK=$NOW
    sleep 0.5
done
wait "$PID" || { echo "the run failed:" >&2; tail -5 "$WORK/progress.log" >&2; exit 1; }
SECONDS_TAKEN=$(( $(date +%s) - START ))

python3 - "$WORK/result.json" "$PEAK" "$SECONDS_TAKEN" "$LIMIT_MB" <<'PY'
import json, sys
result = json.load(open(sys.argv[1]))
peak_mb = int(sys.argv[2]) / 1024
took = int(sys.argv[3])
limit = int(sys.argv[4])
ok = True
print(f"whole run: {took} s, peak memory {peak_mb:.0f} MB (limit {limit} MB)")
if peak_mb > limit:
    ok = False
    print("  MISSED: memory")
for r in result["renders"]:
    seconds = r["duration"] / 705_600_000
    print(f"{r['preset']}: {seconds:.1f} s of video, {r['speed']}x real time, "
          f"{'checks passed' if r['passed'] else 'CHECKS FAILED'}")
    if r["speed"] <= 1.0:
        ok = False
        print("  MISSED: not faster than real time")
    if not r["passed"]:
        ok = False
g = result["generate"]
print(f"generated: made {g['made']}, reused {g['reused']}, scenes {len(result['renders'])} shapes")
sys.exit(0 if ok else 1)
PY
