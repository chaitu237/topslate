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

step "tests (with an empty home folder: no test may write into a person's folders)"
# Cargo's and rustup's own folders stay where they are; only what the tests see as home changes.
export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
TEST_HOME=$(mktemp -d)
HOME="$TEST_HOME" cargo test --workspace --all-features
# The folders the program uses by default: its data, models and sidecars; the day's spending file
# (under the bundle id); and the projects folder. A test must give its own temporary folder instead.
read -r NAME BUNDLE < <(python3 -c 'import tomllib; b = tomllib.load(open("brand.toml", "rb")); print(b["display_name"], b["bundle_id"])')
left=""
for p in "Library/Application Support/$NAME" "Library/Application Support/$BUNDLE" "Movies/$NAME"; do
    if [ -e "$TEST_HOME/$p" ]; then
        left="$left$(cd "$TEST_HOME" && find "$p" -type f | sort -u | sed 's/^/  ~\//')"$'\n'
    fi
done
rm -rf "$TEST_HOME"
if [ -n "$left" ]; then
    printf 'Tests wrote into the folders a person keeps their own files in (the tests were given an empty home folder):\n%s' "$left" >&2
    exit 1
fi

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
