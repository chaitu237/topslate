#!/usr/bin/env bash
# The single quality gate. Every task ends with this passing.
set -euo pipefail
cd "$(dirname "$0")/.."

step() { printf '\n== %s ==\n' "$1"; }

if [ ! -x tools/ffmpeg/out/bin/ffmpeg ] || [ ! -x tools/ffmpeg/out/bin/ffprobe ]; then
    echo "The media helper is not built. Run: bash tools/ffmpeg/build.sh" >&2
    exit 1
fi

step "format"
cargo fmt --all --check

step "lints"
cargo clippy --workspace --all-targets --all-features -- -D warnings

step "tests"
cargo test --workspace --all-features

step "licences and advisories"
if ! command -v cargo-deny >/dev/null 2>&1; then
    echo "cargo-deny is not installed. Run: cargo install cargo-deny --version 0.20.2 --locked" >&2
    exit 1
fi
cargo deny --all-features check

step "brand"
if hits=$(grep -rIl -e "OpusCraft" -e "app.placeholder.studio" crates/ --include="*.rs" --exclude-dir=topslate-brand); then
    echo "Brand strings must come from topslate-brand, found in:" >&2
    echo "$hits" >&2
    exit 1
fi

step "benchmark harness"
python3 -m unittest discover -s bench
python3 bench/tables.py --check

step "plan order and agent files"
scripts/plan.sh verify
scripts/sync-agent-files.sh --check

printf '\nAll checks passed.\n'
