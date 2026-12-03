# Test Strategy

For engineers and agents deciding what kind of test covers each risk. Details on running tests live in `docs/dev/testing.md`.

## Test levels

1. **Unit and property tests (`cargo test --workspace --all-features`)**
   - Cover exact integer time (`Flicks`), command inverse invariants (property tests in `crates/topslate-core/tests/properties.rs`), validation, caption alignment (`align.rs`), spec parsing/digests (`topslate-spec`), database migrations/locks (`topslate-store`), redaction (`topslate-secrets`), and helper limits (`topslate-media`).
   - Run offline with zero network calls; today 312 pass and 1 Keychain test is `#[ignore]`.

2. **Contract and HTTP boundary tests (`crates/topslate-providers/tests/`)**
   - Use `wiremock` and `Fake`/scripted providers at the HTTP boundary to verify request shapes, schema rejection, 429 backoff limits, HTML-instead-of-image errors, content-refusal non-retry, and key isolation.

3. **Pipeline & CLI end-to-end tests (`topslate-pipeline/tests/`, `topslate-cli/tests/e2e.rs`)**
   - Exercise real SQLite project folders, spec sync, budget/spend caps, voice-check blocking, interrupted renders leaving no partial files, and real FFmpeg/ffprobe export verification using stand-in providers.

4. **Visual and render reference tests (`crates/topslate-render/tests/`)**
   - Pixel comparisons against blessed PNGs in `crates/topslate-render/tests/reference/` (`<= 1/1000` pixel tolerance) plus invariant checks on safe zones, contrast ratio, and camera framing.

5. **Golden regression suite (`scripts/golden.sh`)**
   - Builds `target/release/topslate` and verifies product promises (`GS1`–`GS8`, `A3`) end to end with `--stand-in=priced`, including exact estimate-to-spend equality, reuse counts, hand-edit safety, and render speed (`>= 60 fps`).

6. **Human and live-provider checks (explicitly approved)**
   - Live Gemini runs (`samples/batteries-80s.video.spec.md`, max `$1.00` per owner-approved run) verify real provider latency, rate limits, and output look/sound (`B1`).
   - Native readers judge voice naturalness/pronunciation (`A8`) and approve rendered PNGs for newly added Indian scripts before blessing (`A7`).
   - VoiceOver / keyboard checks are scheduled for Phase E (`E7`).

## Coverage of major risks

| Risk | Automated guard | Gap / Human check |
|---|---|---|
| Silent overspend or estimate mismatch | `G1`, `G2a`, `G4a`, `G4c`, `G4d`; file-locked ledger & cap tests in `topslate-jobs` | Rejected storyboard retry spend is provider-side; not tracked if job rejects early |
| Corrupted output or cut-off audio | Pre-render `Engine::problems` (`A5`), two-pass ffprobe + EBU R128 checks (`G2b`), atomic write-and-rename | Live visual/audio quality requires human viewing |
| Broken Devanagari / missing glyphs | `devanagari_is_shaped_and_drawn`, `render_refuses_text_no_bundled_font_can_draw`, golden `A3` | Listening test (`A8`) and native checks for 8 more scripts (`A7`) |
| Clobbered hand edits or leaked keys | `G4e`, `SpecChangedOnDisk` tests, `redact.rs` + `doctor_never_prints_a_key` | Manual Keychain test (`--ignored`) |
| Licence / unsafe / brand leak | `cargo deny check`, `#![forbid(unsafe_code)]`, `scripts/check.sh` brand grep | Legal review of codec patent posture before public binary release (`H6`) |
