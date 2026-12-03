# Testing Guide

For contributors and agents modifying Studio. Assumes macOS on Apple silicon with Rust (`rust-toolchain.toml`), `cargo-deny`, `python3`, and `bash`.

## Quick start

Run the quality gate first:

```bash
export TOPSLATE_FFMPEG_DIR="$PWD/tools/ffmpeg/out/bin"
scripts/check.sh
```

If `tools/ffmpeg/out/bin/ffmpeg` is not built yet, build the helper once:

```bash
bash tools/ffmpeg/build.sh
```

Run the end-to-end golden suite (free; uses stand-in providers and the release build):

```bash
export TOPSLATE_FFMPEG_DIR="$PWD/tools/ffmpeg/out/bin"
scripts/golden.sh
```

## Test loop for every change

Follow the loop in `docs/plan/MASTER-PLAN.md` (Section 2.2):

1. Write the test first and run it in isolation. Confirm it fails for the bug or missing feature, not a compile error.
2. Run a single test fast with:

```bash
cargo test -p topslate-core reading_time_counts_what_a_reader_sees
```

3. Implement the smallest change that makes the test pass.
4. Run `scripts/check.sh`. Current baseline output ends with:
   `Plan order is fine: 17 of 49 tasks done.` (the number grows as tasks are done)
   `Agent instruction files are in sync.`
   `All checks passed.`
5. Run `scripts/golden.sh`. Current baseline runs 15 checks (`G1`–`G8`, `A3`, plus sub-checks) and ends with `GOLDEN: all cases passed.`.

## What `scripts/check.sh` checks

| Step | Command | Failure condition |
|---|---|---|
| Format | `cargo fmt --all --check` | Any unformatted Rust file |
| Lints | `cargo clippy --workspace --all-targets --all-features -- -D warnings` | Any warning or `unsafe` usage |
| Tests | `cargo test --workspace --all-features` | Any failing test across all crates (312 passed, 1 ignored today) |
| Licences & advisories | `cargo deny check` | Disallowed licence (GPL/AGPL/unknown) or advisory in `deny.toml` |
| Brand isolation | `grep` for hardcoded `OpusCraft` or bundle IDs | Any literal outside `crates/topslate-brand` |
| Plan & agent sync | `scripts/plan.sh verify` and `scripts/sync-agent-files.sh --check` | Out-of-order ledger task or out-of-sync agent instruction files |

One unit test (`topslate_secrets::keychain::tests::keychain_round_trips`) is marked `#[ignore]` because it modifies the real macOS Keychain. Run it manually only when changing Keychain code:

```bash
cargo test -p topslate-secrets keychain_round_trips -- --ignored
```

## Golden cases and fixtures

`scripts/golden.sh` builds the release binary and exercises `samples/batteries-80s.video.spec.md` against `--stand-in=priced` in a temporary directory (`$0` real spend):

- `G1`, `G4c`: paid runs and edited runs stop without `--approve`.
- `G2a`–`G2c`: estimate matches spent micro-dollars exactly (`780800` for 12 scenes); exported MP4 passes ffprobe stream, resolution, duration, and loudness checks; 37 jobs made, 0 reused, 0 failed.
- `G3`, `G6`: second run with or without flags makes 0 jobs and spends $0.
- `G4a`–`G4e`: hand edit to a narration line recalculates estimate (`58400`), blocks rendering with the stale voice, remakes 3 jobs and reuses 34, and leaves the hand edit untouched in `video.spec.md`.
- `G7`: changing a camera move makes 0 jobs and spends $0.
- `A3`: Hindi Devanagari text passes reading-time validation at `3.0 s` and triggers `narration_too_fast` at `2.0 s`.
- `G5`: render throughput is at least 60 fps (`204 fps` measured on this baseline machine on 2026-11-13).

Provider unit/integration tests in `crates/topslate-providers/tests/` use `wiremock` and in-memory stand-ins (`Fake` / scripted responses) rather than hitting the live network.

Long-project memory and speed can be measured free using stand-ins with `scripts/measure-long.sh`.

## Reference images and how to bless them

`crates/topslate-render/tests/frames.rs` and `text.rs` compare rendered RGBA frames against PNGs stored in `crates/topslate-render/tests/reference/`:

- `caption_bengali.png`
- `caption_gujarati.png`
- `caption_gurmukhi.png`
- `caption_kannada.png`
- `caption_malayalam.png`
- `caption_marathi.png`
- `caption_odia.png`
- `caption_tamil.png`
- `caption_telugu.png`
- `caption_word3.png`
- `push_in_first.png`
- `push_in_last.png`

`assert_matches_reference` (`crates/topslate-render/tests/common/mod.rs`) allows at most 1 pixel in 1,000 to differ by more than 2 per RGB/A channel.

When an intentional visual change or new script test requires updating or creating a reference PNG:

```bash
TOPSLATE_BLESS=1 cargo test -p topslate-render devanagari_is_shaped_and_drawn
```

Inspect the generated PNG in `crates/topslate-render/tests/reference/` by eye (or with a native reader for non-Latin scripts) before committing it, then re-run without `TOPSLATE_BLESS=1` to confirm the comparison passes.

## Benchmarks

`bench/` measures speed and memory and keeps the results as data; see `bench/README.md`. `scripts/check.sh` runs its 12 tests and fails if `bench/RESULTS.md` is out of date. Run `python3 bench/run.py` on a quiet machine before quoting a number, and refresh the tables with `python3 bench/tables.py`.

## Faster clean builds with sccache (optional)

`sccache` keeps compiled crates on disk, so a build from an empty `target/` (after `cargo clean`, in a fresh checkout or on a clean CI machine) finds most of its work already done. It is not needed for the edit-and-test loop, where cargo's own incremental builds are faster, and it is not set in the repository: nothing here requires it.

```bash
brew install sccache
RUSTC_WRAPPER=sccache CARGO_INCREMENTAL=0 cargo build --workspace --all-targets
```

Measured on 2026-11-13 (Apple silicon, other work running): a clean `cargo build --workspace --all-targets` took 79 s without it, 73 s the first time with it (nothing cached yet), and 22 s the second time from a clean `target/` (247 of 247 compilations found; 254 MB of cache). `CARGO_INCREMENTAL=0` is needed because sccache cannot keep incremental builds; leave it on for normal editing.

## What this does not do

- `scripts/check.sh` and `scripts/golden.sh` never contact real paid APIs, verify model quality or voice pronunciation, or test macOS VoiceOver accessibility.
- A green reference-image test only proves pixel stability against a previously blessed PNG; a human must approve new scripts before blessing (`A7`).
- Live Gemini latency, 429 `Retry-After` headers under load, and long-term provider schema drift are not covered by offline runs.

## Agent golden tasks

`bench/agent/` holds five tasks an AI agent must always do right (see `bench/agent/README.md`). Each is
a JSON file: the script to start from, what the person says, what a scripted model does, and what must
hold afterwards. They run free, with stand-in providers.

```bash
scripts/golden.sh                                   # runs them with the other golden cases
cargo test -p topslate-cli --test agent_golden        # the same, with the debug build
cargo build --example agent_golden -p topslate-cli    # needed first if only that test is run: it uses the example as it was last built
```

To add a task, copy one, change the script, the requests, the model's answers and the expectations,
and add its name to the list in `crates/topslate-cli/tests/agent_golden.rs`.
