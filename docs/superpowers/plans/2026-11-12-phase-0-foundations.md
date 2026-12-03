# Phase 0 — Foundations Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Rust workspace in which a video project can be created, edited through undoable commands, closed, reopened and undone across the restart, with the prototype's core timing and timeline behaviour ported and proven by tests, and the two technical unknowns (preview path, FFmpeg packaging) settled by throwaway experiments.

**Architecture:** Four library crates with no interface code. `studio-core` is pure logic (time, model, edit commands with inverses, validation). `studio-spec` reads and writes the spec file and computes its two digests. `studio-store` persists a project folder in SQLite with command history. `studio-secrets` wraps the macOS Keychain and redacts secrets from text. A fifth tiny crate, `studio-brand`, is the only place the product name lives.

**Tech Stack:** Rust 1.98.1, edition 2024. `serde` 1, `serde_json` 1, `serde_yaml_ng` 0.10, `sha2` 0.11, `thiserror` 2, `unicode-segmentation` 1.13, `rusqlite` 0.42 (feature `bundled`), `ulid` 3, `keyring` 4.2, `toml` 1.2. Tests: `proptest` 1.12, `tempfile` 3. Tooling: `cargo-deny` 0.20. Spike only: Dioxus 0.7.x (stable line; 0.8 is alpha and is not used).

**Spec:** [2026-11-11-opuscraft-rust-engine-design.md](../specs/2026-11-11-opuscraft-rust-engine-design.md). Decisions: [decision-log.md](../../decisions/decision-log.md). Prototype sources referred to below live under `prototype/` after Task 1.

## Global Constraints

- Time inside the engine is `Flicks(i64)`, 705,600,000 per second. No `f32`/`f64` time anywhere except the one spec-file boundary named in Task 6.
- `unsafe_code = "forbid"` and `clippy::all = "deny"` for every workspace crate; warnings are errors.
- The strings "OpusCraft", "Studio" as a product name, the bundle identifier, binary name, project-folder extension and Keychain service name appear only in `brand.toml` and are read through `studio-brand`.
- `studio-core` and `studio-spec` perform no file, network or clock access.
- Every edit goes through `studio_core::apply`. Nothing else mutates a `Project`.
- Minimum scene duration is 1.2 s (`Flicks(846_720_000)`). Maximum is 600 s (`Flicks(423_360_000_000)`).
- A secret value never appears in `Debug`, `Display`, logs or serialized output.
- All file writes that replace a file go to a temporary name in the same folder, then rename.
- Git: local repository only. No remote is added and nothing is pushed.
- Each task ends with `scripts/check.sh` passing.

## Plan-level decisions (added to the decision log as D-080 to D-089)

| ID | Decision | Why |
|---|---|---|
| D-080 | `git init` here; the export is committed untouched on `main`, then moved into `prototype/` on branch `phase-0-foundations` | Keeps the prototype intact and recoverable while freeing the root for the workspace |
| D-081 | Rust edition 2024, toolchain pinned to 1.98.1 | Already installed; reproducible builds |
| D-082 | A scene has both `duration` (what the timeline plays) and `target_duration` (what the spec asks for) | Design 7.1 and D-017: voice length sets the first, the spec holds the second |
| D-083 | Trims and rolls do not touch the script; split, move, delete, narration, camera and style do | Design 7.2a: fine edits must not reopen script approval |
| D-084 | The prototype's 30-second cap on a trimmed scene is replaced by 600 s | Long-form scenes; narration length now sets scene length |
| D-085 | Approval counts only when the pinned digest equals the current script digest | The prototype accepted an approval with no pin; a sold product should not |
| D-086 | Brief digest covers title, topic, thesis, recipe. Script digest covers scenes, render settings and the document body. Schedule and target platforms are in neither | Changing when or where a video is published must not invalidate what was approved |
| D-087 | On a script-changing edit the spec file is written before the database commit. Opening never applies a changed spec by itself; it reports it and the caller decides | A crash can keep the in-flight script edit but never lose earlier work; design 8.5 forbids modifying on open |
| D-088 | `serde_yaml_ng` replaces the deprecated `serde_yaml` used by the prototype | Maintained fork with the same interface |
| D-089 | Known limitation: when the app rewrites the spec file, YAML comments in the front matter are lost; the Markdown body is preserved exactly | Acceptable for phase 0; revisit if owners hand-annotate specs |

## Review Focus

1. **Spec file edited by hand into something invalid while the app is closed** — the project opens unchanged and reports the problem. Test in Task 9.
2. **The same project opened by two processes (app and command line)** — the second writer is refused with a stale-revision error; nothing is corrupted. Test in Task 8.
3. **A project written by a newer version** — refused with a clear message; the file is not touched. Test in Task 9.
4. **Narration that is empty, one word, has no spaces, or is only emoji** — split and word timing never panic and never produce an empty scene. Tests in Tasks 4 and 5.
5. **Importing a missing, unreadable or very large media file** — an error, not a panic; memory stays flat; no partial file under the final name. Test in Task 9.

Also covered where it belongs: project folders whose path contains spaces and non-ASCII characters (Task 8).

## File Structure

```
Cargo.toml  rust-toolchain.toml  rustfmt.toml  deny.toml  brand.toml  .gitignore
scripts/check.sh
crates/studio-brand/    Cargo.toml  build.rs  src/lib.rs
crates/studio-core/     src/{lib,time,ids,model,command,apply,validate,captions,diff,testing}.rs
                        tests/{timeline_ops,properties}.rs
crates/studio-spec/     src/{lib,document,digest,approval,convert}.rs
                        tests/{parse,digests,convert}.rs  tests/fixtures/prototype.video.spec.md
crates/studio-store/    src/{lib,error,schema,migrate,store,history,spec_sync,assets,snapshots}.rs
                        tests/{lifecycle,concurrency,spec_sync,assets,migrate}.rs
crates/studio-secrets/  src/{lib,secret,memory,keychain,redact}.rs
spikes/preview/  spikes/ffmpeg/        (not workspace members; throwaway)
prototype/                              (the AI Studio export, unchanged)
docs/
```

## Prototype tests: where each one lands

| Prototype test (`prototype/src/engine/engine.test.ts`) | Lands in |
|---|---|
| Flicks divide frame and sample rates; timecode | Task 2 |
| Even dimensions | Task 2 |
| Word cues for Devanagari and emoji; read time | Task 5 |
| Split, trim, reorder, ripple delete keep the timeline contiguous | Task 4 (its OTIO assertion moves to phase 1) |
| Roll edit keeps total; markers stay sorted | Task 4 (its filler-word part moves to phase 4) |
| Snapshot diffs | Task 5 |
| Spec is the source of truth; edits invalidate; approval does not | Tasks 6 and 7 (the scheduler part moves to phase 5) |
| Camera scoring, memory governor, compliance, workflow cloner, recipes, radar, exports, spring solver, swarm, ArtCraft bridge | Later phases or parked, per the design |

---

### Task 1: Repository, workspace, brand and checks

**Files:**
- Create: `Cargo.toml`, `rust-toolchain.toml`, `rustfmt.toml`, `deny.toml`, `brand.toml`, `.gitignore`, `scripts/check.sh`, `crates/studio-brand/{Cargo.toml,build.rs,src/lib.rs}`
- Move: every existing top-level item except `docs/` into `prototype/`

**Interfaces:**
- Produces: `studio_brand::{DISPLAY_NAME, BINARY_NAME, BUNDLE_ID, PROJECT_EXTENSION, KEYCHAIN_SERVICE}`, all `&'static str`; `scripts/check.sh`.

- [ ] **Step 1: Initialise git and preserve the export.** `git init -b main`; `.gitignore` with `target/`, `.DS_Store`, `node_modules/`, `*.studioproj/cache/`; commit everything as "Import AI Studio export as received".
- [ ] **Step 2: Branch and move.** `git switch -c phase-0-foundations`; `git mv` every top-level item except `docs/` and `.gitignore` into `prototype/`; commit "Move prototype export into prototype/".
- [ ] **Step 3: Write `brand.toml`** with exactly:

```toml
display_name = "Studio"
binary_name = "studio"
bundle_id = "app.placeholder.studio"
project_extension = "studioproj"
keychain_service = "app.placeholder.studio"
```

- [ ] **Step 4: Write the failing test** in `crates/studio-brand/src/lib.rs`:

```rust
#[test]
fn brand_values_come_from_brand_toml() {
    assert_eq!(DISPLAY_NAME, "Studio");
    assert_eq!(BINARY_NAME, "studio");
    assert_eq!(BUNDLE_ID, "app.placeholder.studio");
    assert_eq!(PROJECT_EXTENSION, "studioproj");
    assert_eq!(KEYCHAIN_SERVICE, "app.placeholder.studio");
}
```

- [ ] **Step 5: Implement.** `build.rs` reads `../../brand.toml` with the `toml` crate, writes `$OUT_DIR/brand.rs` containing five `pub const … : &str` lines, and emits `cargo:rerun-if-changed=../../brand.toml`. `lib.rs` is `include!(concat!(env!("OUT_DIR"), "/brand.rs"));`. A missing or malformed key fails the build with the key's name.
- [ ] **Step 6: Workspace files.** Root `Cargo.toml`: `resolver = "3"`, `members = ["crates/*"]`, `exclude = ["prototype", "spikes"]`, `[workspace.package]` with `edition = "2024"`, `rust-version = "1.98"`, `license = "LicenseRef-Proprietary"`, `publish = false`; `[workspace.lints.rust] unsafe_code = "forbid"`; `[workspace.lints.clippy] all = { level = "deny", priority = -1 }`; `[workspace.dependencies]` pinning the versions in Tech Stack. `rust-toolchain.toml`: channel `1.98.1`, components `rustfmt`, `clippy`. `rustfmt.toml`: `max_width = 100`. `deny.toml`: advisories on; licences allowed: MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, Unicode-3.0, MPL-2.0; bans: deny multiple versions as warn.
- [ ] **Step 7: `scripts/check.sh`** (executable, `set -euo pipefail`) runs in order: `cargo fmt --all --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace`; `cargo deny check` (prints an install hint and exits non-zero if `cargo-deny` is missing); then a brand check: fail if `grep -rIl -e "OpusCraft" -e "app.placeholder.studio" crates/ --include="*.rs" --exclude-dir=studio-brand` prints anything. In `deny.toml`, set `[licenses.private] ignore = true` so the workspace's own unpublished crates are not licence-checked.
- [ ] **Step 8: Install tooling and run.** `cargo install cargo-deny --version 0.20.2 --locked`; `scripts/check.sh`. Expected: all five stages pass, one test.
- [ ] **Step 9: Commit** "Add workspace, brand crate and check script".

---

### Task 2: Time (`studio-core::time`)

**Files:** Create `crates/studio-core/{Cargo.toml,src/lib.rs,src/time.rs}`

**Interfaces — Produces:**

```rust
pub const FLICKS_PER_SECOND: i64 = 705_600_000;
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Flicks(pub i64);
impl Flicks {
    pub const ZERO: Flicks;
    pub const fn from_millis(ms: i64) -> Flicks;
    pub const fn to_millis(self) -> i64;                      // floors
    pub fn from_frames(frames: i64, fps: Fps) -> Flicks;
    pub fn to_frames(self, fps: Fps) -> i64;                  // floors; negative input gives 0
    pub fn from_samples(samples: i64, rate: SampleRate) -> Flicks;
    pub fn to_samples(self, rate: SampleRate) -> i64;         // floors
    pub fn timecode(self, fps: Fps) -> String;                // "HH:MM:SS:FF"
}
// Add, Sub, AddAssign, SubAssign, Neg, Sum for Flicks
pub enum Fps { F24, F25, F30, F48, F50, F60 }                 // serde as the integer; as_i64()
pub enum SampleRate { Hz44100, Hz48000 }                      // as_i64()
pub fn even_dimensions(width: u32, height: u32) -> (u32, u32);// round down to even, minimum 2
```

- [ ] **Step 1: Write the failing tests** in `time.rs`:

```rust
#[test] fn flicks_divide_every_supported_rate() {
    for r in [24, 25, 30, 48, 50, 60, 100, 120, 44_100, 48_000, 96_000] {
        assert_eq!(FLICKS_PER_SECOND % r, 0, "rate {r}");
    }
}
#[test] fn millis_round_trip() {
    assert_eq!(Flicks::from_millis(2_500).0, 1_764_000_000);
    assert_eq!(Flicks::from_millis(2_500).to_millis(), 2_500);
}
#[test] fn frames_and_timecode() {
    assert_eq!(Flicks::from_frames(25, Fps::F24).timecode(Fps::F24), "00:00:01:01");
    assert_eq!(Flicks::from_frames(24 * 3_661, Fps::F24).timecode(Fps::F24), "01:01:01:00");
    assert_eq!(Flicks(-5).to_frames(Fps::F30), 0);
}
#[test] fn samples_are_exact() {
    assert_eq!(Flicks::from_samples(48_000, SampleRate::Hz48000), Flicks(FLICKS_PER_SECOND));
    assert_eq!(Flicks(FLICKS_PER_SECOND).to_samples(SampleRate::Hz44100), 44_100);
}
#[test] fn even_dimensions_round_down() {
    assert_eq!(even_dimensions(1081, 1921), (1080, 1920));
    assert_eq!(even_dimensions(1920, 1080), (1920, 1080));
    assert_eq!(even_dimensions(1, 0), (2, 2));
}
#[test] fn fps_serializes_as_integer() {
    assert_eq!(serde_json::to_string(&Fps::F24).unwrap(), "24");
    assert_eq!(serde_json::from_str::<Fps>("60").unwrap(), Fps::F60);
    assert!(serde_json::from_str::<Fps>("23").is_err());
}
```

- [ ] **Step 2: Run** `cargo test -p studio-core time` — expected: fails to compile (items undefined).
- [ ] **Step 3: Implement** the interface above. No floating point.
- [ ] **Step 4: Run** `cargo test -p studio-core time` — expected: 6 passed.
- [ ] **Step 5: Commit** "studio-core: integer time".

---

### Task 3: Model (`studio-core::{ids, model, testing}`)

**Files:** Create `crates/studio-core/src/{ids.rs,model.rs,testing.rs}`

**Interfaces — Produces:**

```rust
// ids.rs — each: #[serde(transparent)] newtype over String, with new(impl Into<String>) and as_str()
pub struct SceneId; pub struct MarkerId; pub struct TrackId; pub struct ClipId;
pub struct AssetHash;            // AssetHash::parse(&str) -> Option<AssetHash>: exactly 64 lowercase hex chars

// model.rs — all Clone, Debug, PartialEq, Eq, Serialize, Deserialize
pub const MIN_SCENE_DURATION: Flicks = Flicks(846_720_000);
pub const MAX_SCENE_DURATION: Flicks = Flicks(423_360_000_000);
pub enum Aspect { Landscape, Vertical }                 // serde "16:9" / "9:16"
pub struct Project { pub id: String, pub title: String, pub fps: Fps, pub aspect: Aspect, pub sequence: Sequence }
pub struct Sequence { pub scenes: Vec<Scene>, pub markers: Vec<Marker>, #[serde(default)] pub tracks: Vec<Track> }
pub struct Scene {
    pub id: SceneId, pub title: String, pub narration: String,
    pub duration: Flicks, pub target_duration: Flicks,
    pub camera_rig: String, pub style: String, pub callout: Option<String>,
    pub picture: Option<AssetHash>, pub voice: Option<AssetHash>, pub j_cut_lead: Flicks,
}
pub enum MarkerCategory { Chapter, Hook, Sfx, Cta }     // serde snake_case
pub struct Marker { pub id: MarkerId, pub label: String, pub at: Flicks, pub category: MarkerCategory }
pub enum TrackKind { Video, Audio, Caption }
pub struct Track { pub id: TrackId, pub kind: TrackKind, pub clips: Vec<Clip> }
pub struct Clip { pub id: ClipId, pub asset: AssetHash, pub start: Flicks, pub duration: Flicks, pub source_in: Flicks }
impl Sequence {
    pub fn total_duration(&self) -> Flicks;
    pub fn scene_start(&self, index: usize) -> Flicks;                 // sum of earlier durations
    pub fn scene_index(&self, id: &SceneId) -> Option<usize>;
    pub fn scene_at(&self, t: Flicks) -> Option<(usize, Flicks)>;      // (index, offset inside scene); t clamped to [0, total-1]; None when empty
}

// testing.rs — behind cargo feature "testing"
pub fn seed_project() -> Project;
```

Scene start is never stored: scenes are contiguous by construction. `tracks` carries types only in this phase; commands for free tracks arrive in phase 3.

`seed_project()` is exactly: id `proj_solid_state_2026`, title `Why Solid-State Batteries Break the 450 Wh/kg Barrier`, `Fps::F24`, `Aspect::Landscape`, no markers, four scenes with ids `scene_01`…`scene_04`, durations and target durations 6000, 6500, 6000, 6000 ms, camera rigs `low_angle_24mm`, `closeup_85mm`, `ots_50mm`, `push_in_35mm`, styles `documentary_evidence`, `blueprint_technical`, `data_motion`, `editorial_kinetic`, and titles, narrations and callouts copied from the four scenes in `prototype/video.spec.md`; `picture`, `voice` none; `j_cut_lead` zero.

- [ ] **Step 1: Write the failing tests** in `model.rs`:

```rust
#[test] fn seed_is_contiguous_and_24_5_seconds() {
    let p = seed_project();
    assert_eq!(p.sequence.scenes.len(), 4);
    assert_eq!(p.sequence.total_duration(), Flicks::from_millis(24_500));
    assert_eq!(p.sequence.scene_start(2), Flicks::from_millis(12_500));
}
#[test] fn scene_at_clamps() {
    let s = seed_project().sequence;
    assert_eq!(s.scene_at(Flicks::from_millis(2_600)), Some((0, Flicks::from_millis(2_600))));
    assert_eq!(s.scene_at(Flicks::from_millis(6_000)), Some((1, Flicks::ZERO)));
    assert_eq!(s.scene_at(Flicks::from_millis(99_000)).unwrap().0, 3);
    assert_eq!(s.scene_at(Flicks(-1)), Some((0, Flicks::ZERO)));
    assert_eq!(Sequence { scenes: vec![], markers: vec![], tracks: vec![] }.scene_at(Flicks::ZERO), None);
}
#[test] fn asset_hash_rejects_anything_but_64_lower_hex() {
    assert!(AssetHash::parse(&"a".repeat(64)).is_some());
    assert!(AssetHash::parse(&"A".repeat(64)).is_none());
    assert!(AssetHash::parse("../etc/passwd").is_none());
    assert!(AssetHash::parse(&"a".repeat(63)).is_none());
}
#[test] fn project_json_round_trips_and_aspect_is_readable() {
    let p = seed_project();
    let json = serde_json::to_string(&p).unwrap();
    assert!(json.contains("\"16:9\""));
    assert_eq!(serde_json::from_str::<Project>(&json).unwrap(), p);
}
```

- [ ] **Step 2: Run** `cargo test -p studio-core --features testing model` — expected: compile failure.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** — expected: 4 passed.
- [ ] **Step 5: Commit** "studio-core: project model".

---

### Task 4: Edit commands with inverses (`studio-core::{command, apply}`)

**Files:** Create `crates/studio-core/src/{command.rs,apply.rs}`, `crates/studio-core/tests/{timeline_ops.rs,properties.rs}`

**Interfaces — Produces:**

```rust
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Command {
    SplitScene { at: Flicks, left_id: SceneId, right_id: SceneId },
    TrimScene { scene: SceneId, delta: Flicks },
    RollEdit { left: SceneId, delta: Flicks },
    MoveScene { scene: SceneId, to_index: usize },
    DeleteScene { scene: SceneId },
    SpliceScenes { index: usize, remove: usize, insert: Vec<Scene> },
    SetSceneDuration { scene: SceneId, duration: Flicks },
    SetNarration { scene: SceneId, narration: String },
    SetCamera { scene: SceneId, camera_rig: String },
    SetStyle { scene: SceneId, style: String },
    AddMarker { marker: Marker },
    RemoveMarker { marker: MarkerId },
    ReplaceScript { title: String, fps: Fps, aspect: Aspect, scenes: Vec<Scene> },
}
pub struct Applied { pub project: Project, pub inverse: Command, pub touches_script: bool }
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum EditError {
    SceneNotFound(SceneId), MarkerNotFound(MarkerId), DuplicateId(String),
    SplitTooCloseToEdge, NoFollowingScene, LastScene, NoChange, IndexOutOfRange, DurationOutOfRange, EmptyScript,
}
pub fn apply(project: &Project, command: &Command) -> Result<Applied, EditError>;
```

Rules the tests do not fully determine:

| Command | Behaviour | Inverse | Touches script |
|---|---|---|---|
| `SplitScene` | Finds the scene under `at` with `scene_at`. Both halves must be ≥ `MIN_SCENE_DURATION`, else `SplitTooCloseToEdge`. Words are split on whitespace; split index = `clamp((2·words·offset + duration) / (2·duration), 1, words−1)`. With fewer than two words the left keeps the narration and the right gets `"{narration} (cont.)"`. Titles get `" (Part 1)"` and `" (Part 2)"`. Both halves copy every other field; `duration` and `target_duration` are each half's own length. New ids must be unused, else `DuplicateId` | `SpliceScenes { index, remove: 2, insert: [original] }` | yes |
| `TrimScene` | New duration = `clamp(old + delta, MIN, MAX)`; unchanged gives `NoChange` | `SetSceneDuration` with the old value | no |
| `RollEdit` | `left` must have a following scene, else `NoFollowingScene`. Delta clamped to `[−(left−MIN), right−MIN]`; zero gives `NoChange` | `RollEdit { left, delta: −effective }` | no |
| `MoveScene` | `to_index` must be `< len`, else `IndexOutOfRange`; same index gives `NoChange` | `MoveScene` back to the old index | yes |
| `DeleteScene` | Refuses the only scene with `LastScene` | `SpliceScenes { index, remove: 0, insert: [scene] }` | yes |
| `SpliceScenes` | `index + remove ≤ len` else `IndexOutOfRange`; result must be non-empty (`LastScene`) with unique ids (`DuplicateId`) and durations in range (`DurationOutOfRange`) | `SpliceScenes { index, remove: insert.len(), insert: removed }` | yes |
| `SetSceneDuration` | Must be within `[MIN, MAX]` else `DurationOutOfRange`; unchanged gives `NoChange` | same with old value | no |
| `SetNarration`, `SetCamera`, `SetStyle` | Unchanged gives `NoChange` | same with old value | yes |
| `AddMarker` | Id must be unused. `at` is clamped to `[0, total]`. Markers are kept sorted by `at`, ties by id | `RemoveMarker` | no |
| `RemoveMarker` | `MarkerNotFound` if absent | `AddMarker` with the removed marker | no |
| `ReplaceScript` | `scenes` must be non-empty (`EmptyScript`), ids unique, durations in range. Replaces title, fps, aspect and scenes; markers and tracks are kept | `ReplaceScript` with the old values | yes |

Markers are never moved by scene edits; one that ends up past the end is reported by validation (Task 5).

- [ ] **Step 1: Write the failing tests** in `tests/timeline_ops.rs` (helper `ms(n) = Flicks::from_millis(n)`, `sid(s) = SceneId::new(s)`):

```rust
#[test] fn split_trim_move_delete_keep_the_timeline_contiguous() {
    let p0 = seed_project();
    let total0 = p0.sequence.total_duration();
    let split = apply(&p0, &Command::SplitScene { at: ms(2_600), left_id: sid("s1a"), right_id: sid("s1b") }).unwrap();
    assert_eq!(split.project.sequence.scenes.len(), 5);
    assert_eq!(split.project.sequence.total_duration(), total0);
    assert_eq!(split.project.sequence.scenes[0].duration, ms(2_600));
    assert_eq!(split.project.sequence.scenes[1].duration, ms(3_400));
    assert!(split.project.sequence.scenes[0].title.ends_with(" (Part 1)"));
    assert!(split.touches_script);

    let trimmed = apply(&split.project, &Command::TrimScene { scene: sid("s1a"), delta: ms(1_000) }).unwrap();
    assert_eq!(trimmed.project.sequence.total_duration(), total0 + ms(1_000));
    assert!(!trimmed.touches_script);

    let moved = apply(&trimmed.project, &Command::MoveScene { scene: sid("s1a"), to_index: 1 }).unwrap();
    assert_eq!(moved.project.sequence.scenes[1].id, sid("s1a"));

    let first = moved.project.sequence.scenes[0].id.clone();
    let deleted = apply(&moved.project, &Command::DeleteScene { scene: first }).unwrap();
    assert_eq!(deleted.project.sequence.scenes.len(), 4);
}
#[test] fn split_refuses_within_1_2_seconds_of_an_edge() {
    let p = seed_project();
    let cmd = |at| Command::SplitScene { at, left_id: sid("a"), right_id: sid("b") };
    assert_eq!(apply(&p, &cmd(ms(1_199))).unwrap_err(), EditError::SplitTooCloseToEdge);
    assert_eq!(apply(&p, &cmd(ms(4_801))).unwrap_err(), EditError::SplitTooCloseToEdge);
    assert!(apply(&p, &cmd(ms(1_200))).is_ok());
}
#[test] fn split_handles_awkward_narration() {
    for text in ["", "word", "बैटरीक्षमता", "🚀🚀🚀"] {
        let mut p = seed_project();
        p.sequence.scenes[0].narration = text.to_string();
        let out = apply(&p, &Command::SplitScene { at: ms(3_000), left_id: sid("a"), right_id: sid("b") }).unwrap();
        assert_eq!(out.project.sequence.scenes[0].narration, text);
        assert_eq!(out.project.sequence.scenes[1].narration, format!("{text} (cont.)"));
    }
}
#[test] fn roll_edit_keeps_total_and_clamps() {
    let p = seed_project();
    let total = p.sequence.total_duration();
    let r = apply(&p, &Command::RollEdit { left: sid("scene_01"), delta: ms(400) }).unwrap();
    assert_eq!(r.project.sequence.total_duration(), total);
    assert_eq!(r.project.sequence.scenes[0].duration, ms(6_400));
    assert_eq!(r.project.sequence.scenes[1].duration, ms(6_100));
    let big = apply(&p, &Command::RollEdit { left: sid("scene_01"), delta: ms(60_000) }).unwrap();
    assert_eq!(big.project.sequence.scenes[1].duration, MIN_SCENE_DURATION);
    assert_eq!(apply(&p, &Command::RollEdit { left: sid("scene_04"), delta: ms(400) }).unwrap_err(), EditError::NoFollowingScene);
}
#[test] fn trim_clamps_to_min_and_max() {
    let p = seed_project();
    let short = apply(&p, &Command::TrimScene { scene: sid("scene_01"), delta: ms(-60_000) }).unwrap();
    assert_eq!(short.project.sequence.scenes[0].duration, MIN_SCENE_DURATION);
    let long = apply(&p, &Command::TrimScene { scene: sid("scene_01"), delta: ms(10_000_000) }).unwrap();
    assert_eq!(long.project.sequence.scenes[0].duration, MAX_SCENE_DURATION);
    assert_eq!(apply(&short.project, &Command::TrimScene { scene: sid("scene_01"), delta: ms(-1) }).unwrap_err(), EditError::NoChange);
}
#[test] fn cannot_delete_the_only_scene() {
    let mut p = seed_project();
    p.sequence.scenes.truncate(1);
    assert_eq!(apply(&p, &Command::DeleteScene { scene: sid("scene_01") }).unwrap_err(), EditError::LastScene);
}
#[test] fn markers_stay_sorted_and_clamped() {
    let p = seed_project();
    let mk = |id: &str, at, label: &str| Command::AddMarker { marker: Marker { id: MarkerId::new(id), label: label.into(), at, category: MarkerCategory::Chapter } };
    let a = apply(&p, &mk("m1", ms(8_000), "Midpoint")).unwrap().project;
    let b = apply(&a, &mk("m2", ms(1_500), "Hook")).unwrap().project;
    assert_eq!(b.sequence.markers.iter().map(|m| m.label.as_str()).collect::<Vec<_>>(), ["Hook", "Midpoint"]);
    let c = apply(&b, &mk("m3", ms(999_000), "End")).unwrap().project;
    assert_eq!(c.sequence.markers[2].at, c.sequence.total_duration());
    assert_eq!(apply(&c, &mk("m1", ms(0), "dup")).unwrap_err(), EditError::DuplicateId("m1".into()));
}
#[test] fn command_json_is_tagged() {
    let json = serde_json::to_string(&Command::TrimScene { scene: sid("s"), delta: ms(1) }).unwrap();
    assert!(json.starts_with("{\"type\":\"trim_scene\""));
}
```

- [ ] **Step 2: Write the failing property tests** in `tests/properties.rs`. A `proptest` strategy `arb_command(project: &Project)` picks any command variant with scene ids drawn from the current project, fresh ids from a counter, and times in `0..=total+2s`. Properties, each over sequences of 1–40 commands starting from `seed_project()`, ignoring commands that return `Err`:

```rust
// 1. apply then apply(inverse) returns exactly the previous project
// 2. after every successful apply: scenes non-empty, ids unique, every duration within [MIN, MAX],
//    markers sorted by (at, id)
// 3. apply never panics (including on a project whose narrations are replaced by arbitrary Unicode strings)
// 4. TrimScene, RollEdit, SetSceneDuration, AddMarker, RemoveMarker report touches_script == false; all others true
```

- [ ] **Step 3: Run** `cargo test -p studio-core --features testing --test timeline_ops --test properties` — expected: compile failure.
- [ ] **Step 4: Implement** `Command`, `Applied`, `EditError` in `command.rs` and `apply` in `apply.rs` per the table.
- [ ] **Step 5: Run** the same command — expected: 8 unit tests and 4 properties pass.
- [ ] **Step 6: Commit** "studio-core: edit commands with inverses".

---

### Task 5: Validation, word timing and diffs (`studio-core::{validate, captions, diff}`)

**Files:** Create `crates/studio-core/src/{validate.rs,captions.rs,diff.rs}`

**Interfaces — Produces:**

```rust
// captions.rs
pub struct WordCue { pub word: String, pub start: Flicks, pub end: Flicks }   // offsets inside the scene
pub fn estimate_word_cues(narration: &str, duration: Flicks) -> Vec<WordCue>;
pub fn min_read_time(narration: &str, callout: Option<&str>) -> Flicks;

// validate.rs
pub enum Severity { Warning, Blocking }
pub enum ProblemKind { EmptySequence, DuplicateId, SceneDurationOutOfRange, NarrationTooFast, MarkerOutOfRange, TrackClipsOverlap }
pub struct Problem { pub severity: Severity, pub kind: ProblemKind, pub scene: Option<SceneId>, pub message: String }
pub fn validate(project: &Project) -> Vec<Problem>;

// diff.rs
pub struct ProjectDiff { pub added_scenes: usize, pub removed_scenes: usize, pub camera_changes: usize, pub narration_changes: usize, pub duration_delta: Flicks }
pub fn diff(base: &Project, current: &Project) -> ProjectDiff;
impl ProjectDiff { pub fn summary(&self) -> String; }
```

Algorithms the tests do not determine:

- `min_read_time`: `max(1800 ms, floor(chars · 2000 / 47) ms + (450 ms if the callout is non-blank))`, where `chars` is the count of `char`s in the trimmed narration. (The prototype's 23.5 characters per second, in integer form.)
- `estimate_word_cues`: empty when the narration is blank or the duration is not positive. Words are whitespace-separated; if that gives one word longer than 12 `char`s, use Unicode word boundaries (`unicode_words`) instead. Each word's weight is `max(2, grapheme count)`. Usable time is `max(400 ms, 94% of duration)`, starting after a lead of 3% of duration. Each word gets its share of usable time by weight using integer division; `end` is capped at `duration`. This is the fallback estimate; real timings come from transcription in phase 1.
- `validate`: `EmptySequence`, `DuplicateId`, `SceneDurationOutOfRange` are `Blocking`. `NarrationTooFast` (scene duration `<` `min_read_time`), `MarkerOutOfRange` (marker `at` `>` total), `TrackClipsOverlap` are `Warning`. Messages are plain sentences naming the scene title.
- `ProjectDiff::summary`: parts joined by `" · "` in this order: `"+N scene"`/`"+N scenes"`, `"-N scene(s)"`, `"N camera change(s)"`, `"N script edit(s)"`, and the duration as a signed number of seconds with one decimal and `s` (for example `"+1.5s"`) only when the absolute delta is at least 50 ms. No parts gives `"No changes"`.

- [ ] **Step 1: Write the failing tests:**

```rust
// captions.rs
#[test] fn word_cues_keep_devanagari_and_emoji_whole() {
    let cues = estimate_word_cues("बैटरी क्षमता 🚀 450 Wh/kg", Flicks::from_millis(4_000));
    assert_eq!(cues.len(), 5);
    assert_eq!(cues[0].word, "बैटरी");
    assert_eq!(cues[0].start, Flicks::from_millis(120));
    assert!(cues.windows(2).all(|w| w[0].end <= w[1].start));
    assert!(cues.last().unwrap().end <= Flicks::from_millis(4_000));
}
#[test] fn word_cues_handle_degenerate_input() {
    assert!(estimate_word_cues("", Flicks::from_millis(4_000)).is_empty());
    assert!(estimate_word_cues("   ", Flicks::from_millis(4_000)).is_empty());
    assert!(estimate_word_cues("word", Flicks::ZERO).is_empty());
    assert_eq!(estimate_word_cues("🚀", Flicks::from_millis(2_000)).len(), 1);
}
#[test] fn read_time_has_a_floor_and_counts_callouts() {
    assert_eq!(min_read_time("Short line", None), Flicks::from_millis(1_800));
    let text = "a".repeat(94);
    assert_eq!(min_read_time(&text, None), Flicks::from_millis(4_000));
    assert_eq!(min_read_time(&text, Some("450 Wh/kg")), Flicks::from_millis(4_450));
    assert_eq!(min_read_time(&text, Some("  ")), Flicks::from_millis(4_000));
}
// validate.rs
#[test] fn seed_project_is_clean() { assert!(validate(&seed_project()).is_empty()); }
#[test] fn fast_narration_and_stray_marker_are_warnings() {
    let mut p = seed_project();
    p.sequence.scenes[0].duration = MIN_SCENE_DURATION;
    p.sequence.markers.push(Marker { id: MarkerId::new("m"), label: "late".into(), at: Flicks::from_millis(999_000), category: MarkerCategory::Cta });
    let kinds: Vec<_> = validate(&p).into_iter().map(|x| (x.kind, x.severity)).collect();
    assert!(kinds.contains(&(ProblemKind::NarrationTooFast, Severity::Warning)));
    assert!(kinds.contains(&(ProblemKind::MarkerOutOfRange, Severity::Warning)));
}
#[test] fn empty_sequence_blocks() {
    let mut p = seed_project(); p.sequence.scenes.clear();
    assert!(validate(&p).iter().any(|x| x.kind == ProblemKind::EmptySequence && x.severity == Severity::Blocking));
}
// diff.rs
#[test] fn diff_counts_scenes_cameras_and_duration() {
    let base = seed_project();
    let s = apply(&base, &Command::SplitScene { at: Flicks::from_millis(3_000), left_id: SceneId::new("a"), right_id: SceneId::new("b") }).unwrap().project;
    let t = apply(&s, &Command::TrimScene { scene: SceneId::new("a"), delta: Flicks::from_millis(1_500) }).unwrap().project;
    let c = apply(&t, &Command::SetCamera { scene: SceneId::new("scene_02"), camera_rig: "birds_eye_18mm".into() }).unwrap().project;
    let d = diff(&base, &c);
    assert_eq!((d.added_scenes, d.removed_scenes, d.camera_changes, d.narration_changes), (2, 1, 1, 0));
    assert_eq!(d.duration_delta, Flicks::from_millis(1_500));
    assert_eq!(d.summary(), "+2 scenes · -1 scene · 1 camera change · +1.5s");
    assert_eq!(diff(&base, &base).summary(), "No changes");
}
```

- [ ] **Step 2: Run** `cargo test -p studio-core --features testing` — expected: compile failure.
- [ ] **Step 3: Implement** the three modules.
- [ ] **Step 4: Run** — expected: all `studio-core` tests pass.
- [ ] **Step 5: Commit** "studio-core: validation, word timing estimate, diffs".

---

### Task 6: Spec file (`studio-spec::{document, digest, approval}`)

**Files:** Create `crates/studio-spec/{Cargo.toml,src/lib.rs,src/document.rs,src/digest.rs,src/approval.rs}`, `tests/{parse.rs,digests.rs}`; copy `prototype/video.spec.md` to `tests/fixtures/prototype.video.spec.md`

**Interfaces — Produces:**

```rust
pub struct VideoSpec { pub front: Frontmatter, pub body: String }
pub struct Frontmatter {
    pub rfc_id: String, pub schema_version: String, pub project_id: String, pub title: String,
    #[serde(default)] pub topic: Option<String>,
    pub recipe_ref: String, pub creator_thesis: String,
    pub schedule: Schedule, pub human_approval: Approval, pub render: Render,
    pub target_platforms: Vec<String>, pub scenes: Vec<SceneSpec>,
    #[serde(flatten)] pub extra: BTreeMap<String, serde_yaml_ng::Value>,   // unknown keys survive a rewrite
}
pub struct Schedule { pub cron: String, pub timezone: String, #[serde(default = "one")] pub max_concurrent_runs: u8 }
pub enum ApprovalStatus { Pending, Approved, Rejected }                      // serde snake_case
pub struct Approval { pub require_human_signoff: bool, pub status: ApprovalStatus, pub reviewer: Option<String>,
                      pub approved_at: Option<String>, pub approved_spec_sha256: Option<String> }
pub struct Render { pub fps: u32, pub primary_aspect_ratio: String, pub secondary_aspect_ratio: Option<String>,
                    pub target_lufs: i8, pub c2pa_manifest_v2_4: bool, pub contains_synthetic_media: bool }
pub struct SceneSpec { pub id: String, pub title: String, pub duration_sec: f64, pub camera_rig: String,
                       pub opuscar_style: String, pub narration: String, pub data_callout: Option<String> }
#[derive(Clone, Debug, PartialEq, Eq)] pub struct Digest(String);          // 64 lowercase hex; as_str()
#[derive(Debug, thiserror::Error)]
pub enum SpecError { MissingFrontmatter, InvalidYaml(String), ThesisTooShort, NoPlatforms, NoScenes,
                     DuplicateSceneId(String), BadDuration(String), UnsupportedFps(u32), BadCron(String) }
impl VideoSpec {
    pub fn parse(raw: &str) -> Result<VideoSpec, SpecError>;
    pub fn to_markdown(&self) -> String;                // "---\n{yaml}---\n\n{body}\n"
    pub fn brief_digest(&self) -> Digest;
    pub fn script_digest(&self) -> Digest;
    pub fn approve(&mut self, reviewer: &str, approved_at: &str);
    pub fn is_approved(&self) -> bool;
}
```

Rules:

- `parse`: normalise `\r\n` to `\n`; leading whitespace allowed; must start with `---\n` and contain a closing `\n---\n`, else `MissingFrontmatter`. `body` is the remainder, trimmed. Then validate: thesis ≥ 15 `char`s after trimming; ≥ 1 platform; ≥ 1 scene; scene ids unique; every `duration_sec` finite and within `[1.2, 600]`; `fps` one of 24, 25, 30, 48, 50, 60; `cron` has 5 or 6 whitespace-separated fields.
- The prototype's `model_radar_profile` key is not a named field; it lands in `extra` and is preserved.
- Digests are SHA-256 over `serde_json::to_string` of a `serde_json::json!` object (keys sort). Brief: `title`, `topic`, `creator_thesis`, `recipe_ref`. Script: `scenes`, `render`, `body`.
- `approve` sets status to approved, reviewer, `approved_at`, and pins `approved_spec_sha256` to the current script digest. `is_approved` is true when sign-off is not required, or when status is approved and the pin equals the current script digest.
- `duration_sec` as `f64` is the single place floating-point time is permitted; it is converted in Task 7 and nowhere else.

- [ ] **Step 1: Write the failing tests:**

```rust
// tests/parse.rs
const PROTO: &str = include_str!("fixtures/prototype.video.spec.md");
#[test] fn parses_the_prototype_spec_unchanged() {
    let s = VideoSpec::parse(PROTO).unwrap();
    assert_eq!(s.front.rfc_id, "RFC-2026-042");
    assert_eq!(s.front.scenes.len(), 4);
    assert_eq!(s.front.scenes[1].duration_sec, 6.5);
    assert_eq!(s.front.render.fps, 24);
    assert!(s.front.extra.contains_key("model_radar_profile"));
    assert!(s.body.starts_with("# RFC-2026-042"));
}
#[test] fn rewrite_round_trips_and_keeps_the_body_exactly() {
    let a = VideoSpec::parse(PROTO).unwrap();
    let b = VideoSpec::parse(&a.to_markdown()).unwrap();
    assert_eq!(a.front.scenes.len(), b.front.scenes.len());
    assert_eq!(a.body, b.body);
    assert_eq!(a.brief_digest(), b.brief_digest());
    assert_eq!(a.script_digest(), b.script_digest());
    assert!(b.front.extra.contains_key("model_radar_profile"));
}
#[test] fn windows_line_endings_parse() { assert!(VideoSpec::parse(&PROTO.replace('\n', "\r\n")).is_ok()); }
#[test] fn rejects_bad_documents() {
    assert!(matches!(VideoSpec::parse("# no front matter"), Err(SpecError::MissingFrontmatter)));
    assert!(matches!(VideoSpec::parse("---\ntitle: [unclosed\n---\n"), Err(SpecError::InvalidYaml(_))));
    let short = PROTO.replace("creator_thesis: \"Ceramic", "creator_thesis: \"x\"\nignored: \"Ceramic");
    assert!(matches!(VideoSpec::parse(&short), Err(SpecError::ThesisTooShort)));
    assert!(matches!(VideoSpec::parse(&PROTO.replace("fps: 24", "fps: 23")), Err(SpecError::UnsupportedFps(23))));
    assert!(matches!(VideoSpec::parse(&PROTO.replace("duration_sec: 6.5", "duration_sec: 0.5")), Err(SpecError::BadDuration(_))));
    assert!(matches!(VideoSpec::parse(&PROTO.replace("id: \"scene_02\"", "id: \"scene_01\"")), Err(SpecError::DuplicateSceneId(_))));
    assert!(matches!(VideoSpec::parse(&PROTO.replace("cron: \"0 14 * * 1,4\"", "cron: \"soon\"")), Err(SpecError::BadCron(_))));
}
// tests/digests.rs
#[test] fn narration_edit_changes_script_not_brief() {
    let a = VideoSpec::parse(PROTO).unwrap();
    let mut b = a.clone(); b.front.scenes[0].narration.push('!');
    assert_ne!(a.script_digest(), b.script_digest());
    assert_eq!(a.brief_digest(), b.brief_digest());
}
#[test] fn thesis_edit_changes_brief_not_script() {
    let a = VideoSpec::parse(PROTO).unwrap();
    let mut b = a.clone(); b.front.creator_thesis.push_str(" More.");
    assert_ne!(a.brief_digest(), b.brief_digest());
    assert_eq!(a.script_digest(), b.script_digest());
}
#[test] fn schedule_and_platforms_change_neither() {
    let a = VideoSpec::parse(PROTO).unwrap();
    let mut b = a.clone(); b.front.schedule.cron = "0 9 * * *".into(); b.front.target_platforms.pop();
    assert_eq!((a.brief_digest(), a.script_digest()), (b.brief_digest(), b.script_digest()));
}
#[test] fn approval_pins_the_script_and_goes_stale_on_edit() {
    let mut s = VideoSpec::parse(PROTO).unwrap();
    assert!(!s.is_approved());
    let before = s.script_digest();
    s.approve("producer@example.com", "2026-11-12T10:00:00Z");
    assert_eq!(s.script_digest(), before);
    assert!(s.is_approved());
    let again = VideoSpec::parse(&s.to_markdown()).unwrap();
    assert!(again.is_approved());
    s.front.scenes[0].narration.push('!');
    assert!(!s.is_approved());
}
#[test] fn approved_status_without_a_pin_does_not_count() {
    let raw = PROTO.replace("status: pending", "status: approved");
    assert!(!VideoSpec::parse(&raw).unwrap().is_approved());
}
```

- [ ] **Step 2: Run** `cargo test -p studio-spec` — expected: compile failure.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** — expected: 9 passed.
- [ ] **Step 5: Commit** "studio-spec: parse, write, digests, approval".

---

### Task 7: Spec ↔ project (`studio-spec::convert`)

**Files:** Create `crates/studio-spec/src/convert.rs`, `tests/convert.rs`

**Interfaces:**
- Consumes: `studio_core::{Project, Scene, SceneId, Command, Fps, Aspect, Flicks, apply}`.
- Produces:

```rust
impl VideoSpec {
    pub fn to_replace_script(&self, current: &Project) -> Command;   // always Command::ReplaceScript
    pub fn update_from_project(&mut self, project: &Project);
    pub fn new_project(&self) -> Project;
}
```

Rules:

- Seconds to flicks: `Flicks::from_millis((duration_sec * 1000.0).round() as i64)`. Flicks to seconds: `to_millis() as f64 / 1000.0`.
- `to_replace_script`: for a spec scene whose id exists in `current`, keep that scene's `duration`, `picture`, `voice` and `j_cut_lead`, and take title, narration, camera, style, callout and `target_duration` from the spec. For a new id, `duration = target_duration`, no assets, zero lead. `fps` from `render.fps`; aspect from `primary_aspect_ratio` (`"9:16"` is vertical, anything else landscape).
- `update_from_project`: writes title, `render.fps`, `render.primary_aspect_ratio`, and rebuilds `scenes` from the project in order (`duration_sec` from `target_duration`). Everything else in the spec, including approval fields, is untouched.
- `new_project`: `apply`-free construction of a `Project` with id `project_id`, no markers, no tracks, scenes as for new ids above.

- [ ] **Step 1: Write the failing tests** in `tests/convert.rs`:

```rust
#[test] fn new_project_matches_the_seed() {
    let p = VideoSpec::parse(PROTO).unwrap().new_project();
    assert_eq!(p, studio_core::testing::seed_project());
}
#[test] fn replace_script_keeps_timeline_durations_and_assets_for_known_scenes() {
    let spec = VideoSpec::parse(PROTO).unwrap();
    let mut p = spec.new_project();
    p = apply(&p, &Command::TrimScene { scene: SceneId::new("scene_01"), delta: Flicks::from_millis(700) }).unwrap().project;
    let mut edited = spec.clone();
    edited.front.scenes[0].narration = "New line.".into();
    edited.front.scenes.remove(3);
    let out = apply(&p, &edited.to_replace_script(&p)).unwrap();
    assert_eq!(out.project.sequence.scenes.len(), 3);
    assert_eq!(out.project.sequence.scenes[0].narration, "New line.");
    assert_eq!(out.project.sequence.scenes[0].duration, Flicks::from_millis(6_700));
    assert_eq!(out.project.sequence.scenes[0].target_duration, Flicks::from_millis(6_000));
    assert!(out.touches_script);
}
#[test] fn fine_edits_leave_the_script_digest_alone_and_script_edits_change_it() {
    let mut spec = VideoSpec::parse(PROTO).unwrap();
    let before = spec.script_digest();
    let p = spec.new_project();
    let trimmed = apply(&p, &Command::TrimScene { scene: SceneId::new("scene_01"), delta: Flicks::from_millis(700) }).unwrap().project;
    spec.update_from_project(&trimmed);
    assert_eq!(spec.script_digest(), before);
    let moved = apply(&trimmed, &Command::MoveScene { scene: SceneId::new("scene_01"), to_index: 2 }).unwrap().project;
    spec.update_from_project(&moved);
    assert_ne!(spec.script_digest(), before);
    assert_eq!(spec.front.scenes[2].id, "scene_01");
}
```

- [ ] **Step 2: Run** `cargo test -p studio-spec --test convert` — expected: compile failure.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `cargo test -p studio-spec` — expected: 12 passed.
- [ ] **Step 5: Commit** "studio-spec: convert between spec and project".

---

### Task 8: Project store — create, open, edit, undo (`studio-store`)

**Files:** Create `crates/studio-store/{Cargo.toml,src/lib.rs,src/error.rs,src/schema.rs,src/store.rs,src/history.rs}`, `tests/{lifecycle.rs,concurrency.rs}`

**Interfaces:**
- Consumes: `studio_core::{Project, Command, apply, EditError}`, `studio_spec::{VideoSpec, SpecError}`.
- Produces:

```rust
pub const SCHEMA_VERSION: u32 = 1;
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    AlreadyExists(PathBuf), NotAProject(PathBuf),
    NewerSchema { found: u32, supported: u32 },
    StaleRevision { expected: u64, actual: u64 },
    Edit(#[from] EditError), Spec(#[from] SpecError),
    Sqlite(#[from] rusqlite::Error), Io(#[from] std::io::Error), Corrupt(String),
}
pub struct ProjectStore { /* private */ }
impl ProjectStore {
    pub fn create(dir: &Path, spec: &VideoSpec) -> Result<ProjectStore, StoreError>;
    pub fn open(dir: &Path) -> Result<ProjectStore, StoreError>;
    pub fn dir(&self) -> &Path;
    pub fn project(&self) -> &Project;
    pub fn revision(&self) -> u64;
    pub fn spec(&self) -> &VideoSpec;
    pub fn apply(&mut self, command: Command, base_revision: u64) -> Result<u64, StoreError>;
    pub fn undo(&mut self) -> Result<bool, StoreError>;        // false when nothing to undo
    pub fn redo(&mut self) -> Result<bool, StoreError>;
    pub fn can_undo(&self) -> bool;
    pub fn can_redo(&self) -> bool;
    pub fn reload(&mut self) -> Result<(), StoreError>;        // re-read state after StaleRevision
}
```

Rules:

- `create`: `dir` must not exist (`AlreadyExists`). Creates `dir`, `media/`, `cache/`, `renders/`, `logs/`, writes `video.spec.md` from `spec`, and `project.db` with this schema in one transaction, `journal_mode = WAL`, `synchronous = FULL`, `foreign_keys = ON`:

```sql
CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE project (id INTEGER PRIMARY KEY CHECK (id = 1), revision INTEGER NOT NULL, state_json TEXT NOT NULL);
CREATE TABLE history (seq INTEGER PRIMARY KEY, command_json TEXT NOT NULL, inverse_json TEXT NOT NULL, applied_at_ms INTEGER NOT NULL);
CREATE TABLE snapshots (id TEXT PRIMARY KEY, name TEXT NOT NULL, revision INTEGER NOT NULL, state_json TEXT NOT NULL, created_at_ms INTEGER NOT NULL);
CREATE TABLE assets (hash TEXT PRIMARY KEY, original_name TEXT NOT NULL, byte_len INTEGER NOT NULL, origin_json TEXT NOT NULL, added_at_ms INTEGER NOT NULL);
```

  `meta` holds `schema_version` = `1`, `history_cursor` = `0`, `brief_digest`, `script_digest`. Initial `revision` is `0`; state is `spec.new_project()`.
- `open`: `dir/project.db` must exist (`NotAProject`). Reads state; modifies nothing (schema handling is Task 9).
- `apply`: inside `BEGIN IMMEDIATE`, read `revision` from the database; if it differs from `base_revision` return `StaleRevision` and change nothing. Run `studio_core::apply`. If `touches_script`: `spec.update_from_project`, write `video.spec.md` (temporary file then rename), and store the new digests in `meta`. Delete history rows with `seq > history_cursor`, insert the new row at `cursor + 1`, set cursor, write state, increment revision, commit. On any error nothing in memory changes.
- `undo`: if cursor is 0 return `false`. Apply the stored inverse of row `cursor` through `studio_core::apply`, decrement cursor, increment revision; rewrite the spec when the step touches the script. `redo` re-applies row `cursor + 1`'s command. Both take the same lock and commit path as `apply`.

- [ ] **Step 1: Write the failing tests:**

```rust
// tests/lifecycle.rs   (helpers: spec() parses the fixture; trim(ms) -> Command::TrimScene on scene_01)
#[test] fn create_then_reopen_restores_state() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("Battery film é 日本.studioproj");
    let mut s = ProjectStore::create(&dir, &spec()).unwrap();
    for sub in ["media", "cache", "renders", "logs"] { assert!(dir.join(sub).is_dir()); }
    let r1 = s.apply(trim(700), 0).unwrap();
    assert_eq!(r1, 1);
    drop(s);
    let s2 = ProjectStore::open(&dir).unwrap();
    assert_eq!(s2.revision(), 1);
    assert_eq!(s2.project().sequence.scenes[0].duration, Flicks::from_millis(6_700));
}
#[test] fn undo_and_redo_survive_a_restart() {
    let tmp = tempfile::tempdir().unwrap(); let dir = tmp.path().join("p.studioproj");
    let mut s = ProjectStore::create(&dir, &spec()).unwrap();
    let original = s.project().clone();
    s.apply(trim(700), 0).unwrap();
    s.apply(Command::SetNarration { scene: SceneId::new("scene_02"), narration: "Changed.".into() }, 1).unwrap();
    drop(s);
    let mut s = ProjectStore::open(&dir).unwrap();
    assert!(s.can_undo() && !s.can_redo());
    assert!(s.undo().unwrap()); assert!(s.undo().unwrap()); assert!(!s.undo().unwrap());
    assert_eq!(s.project(), &original);
    drop(s);
    let mut s = ProjectStore::open(&dir).unwrap();
    assert!(s.redo().unwrap());
    assert_eq!(s.project().sequence.scenes[0].duration, Flicks::from_millis(6_700));
}
#[test] fn a_new_edit_after_undo_discards_the_redo_branch() {
    let tmp = tempfile::tempdir().unwrap();
    let mut s = ProjectStore::create(&tmp.path().join("p.studioproj"), &spec()).unwrap();
    s.apply(trim(700), 0).unwrap(); s.undo().unwrap();
    s.apply(trim(300), s.revision()).unwrap();
    assert!(!s.can_redo());
}
#[test] fn failed_edit_changes_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let mut s = ProjectStore::create(&tmp.path().join("p.studioproj"), &spec()).unwrap();
    let err = s.apply(Command::DeleteScene { scene: SceneId::new("nope") }, 0).unwrap_err();
    assert!(matches!(err, StoreError::Edit(EditError::SceneNotFound(_))));
    assert_eq!(s.revision(), 0); assert!(!s.can_undo());
}
#[test] fn script_edits_rewrite_the_spec_file_and_fine_edits_do_not() {
    let tmp = tempfile::tempdir().unwrap(); let dir = tmp.path().join("p.studioproj");
    let mut s = ProjectStore::create(&dir, &spec()).unwrap();
    let read = || std::fs::read_to_string(dir.join("video.spec.md")).unwrap();
    let before = read();
    s.apply(trim(700), 0).unwrap();
    assert_eq!(read(), before);
    s.apply(Command::SetNarration { scene: SceneId::new("scene_01"), narration: "Rewritten.".into() }, 1).unwrap();
    assert!(read().contains("Rewritten."));
    s.undo().unwrap();
    assert!(!read().contains("Rewritten."));
}
#[test] fn create_refuses_an_existing_folder_and_open_refuses_a_non_project() {
    let tmp = tempfile::tempdir().unwrap();
    assert!(matches!(ProjectStore::create(tmp.path(), &spec()), Err(StoreError::AlreadyExists(_))));
    assert!(matches!(ProjectStore::open(tmp.path()), Err(StoreError::NotAProject(_))));
}
// tests/concurrency.rs
#[test] fn second_writer_with_a_stale_revision_is_refused() {
    let tmp = tempfile::tempdir().unwrap(); let dir = tmp.path().join("p.studioproj");
    let mut a = ProjectStore::create(&dir, &spec()).unwrap();
    let mut b = ProjectStore::open(&dir).unwrap();
    a.apply(trim(700), 0).unwrap();
    let err = b.apply(trim(300), 0).unwrap_err();
    assert!(matches!(err, StoreError::StaleRevision { expected: 0, actual: 1 }));
    b.reload().unwrap();
    assert_eq!(b.revision(), 1);
    b.apply(trim(300), 1).unwrap();
    a.reload().unwrap();
    assert_eq!(a.project().sequence.scenes[0].duration, Flicks::from_millis(7_000));
}
```

- [ ] **Step 2: Run** `cargo test -p studio-store` — expected: compile failure.
- [ ] **Step 3: Implement** `error.rs`, `schema.rs` (the DDL constant), `store.rs`, `history.rs`.
- [ ] **Step 4: Run** — expected: 7 passed.
- [ ] **Step 5: Commit** "studio-store: project folder, history, undo across restart".

---

### Task 9: Project store — spec changes on disk, assets, snapshots, versions

**Files:** Create `crates/studio-store/src/{spec_sync.rs,assets.rs,snapshots.rs,migrate.rs}`, `tests/{spec_sync.rs,assets.rs}`. The two migration tests live in a `#[cfg(test)]` module inside `src/migrate.rs`, because `open_with` is crate-private.

**Interfaces — Produces:**

```rust
pub enum SpecStatus { InSync, ChangedOnDisk, InvalidOnDisk(String), Missing }
pub enum AssetOrigin { Imported { original_path: String }, Generated { provider: String, model: String, prompt_version: String } }
pub struct SnapshotInfo { pub id: String, pub name: String, pub revision: u64, pub created_at_ms: i64, pub summary: String }
pub struct Migration { pub to_version: u32, pub sql: &'static str }
impl ProjectStore {
    pub fn spec_status(&self) -> Result<SpecStatus, StoreError>;
    pub fn apply_spec_from_disk(&mut self) -> Result<u64, StoreError>;      // one ReplaceScript entry in history
    pub fn import_asset(&mut self, source: &Path, origin: AssetOrigin) -> Result<AssetHash, StoreError>;
    pub fn asset_path(&self, hash: &AssetHash) -> Option<PathBuf>;
    pub fn create_snapshot(&mut self, name: &str) -> Result<SnapshotInfo, StoreError>;
    pub fn snapshots(&self) -> Result<Vec<SnapshotInfo>, StoreError>;        // newest first; summary = diff(snapshot, current).summary()
    pub fn restore_snapshot(&mut self, id: &str) -> Result<u64, StoreError>; // an undoable ReplaceScript; markers of the snapshot are not restored
    pub(crate) fn open_with(dir: &Path, migrations: &[Migration], target: u32) -> Result<ProjectStore, StoreError>;
}
```

Rules:

- `spec_status`: read `video.spec.md`; absent gives `Missing`; unparsable gives `InvalidOnDisk(message)`; digests equal to those in `meta` gives `InSync`; otherwise `ChangedOnDisk`. `open` never calls `apply_spec_from_disk`.
- `apply_spec_from_disk`: parses the file (errors return `StoreError::Spec`, nothing changes), replaces the in-memory spec, and applies `spec.to_replace_script(project)` through the normal `apply` path without rewriting the file.
- `import_asset`: reads `source` in 64 KiB chunks, hashing with SHA-256 while copying to `media/.incoming-{ulid}`; on success renames to `media/{first two hex}/{remaining 62 hex}`; on any error deletes the temporary file. Importing identical bytes again returns the same hash and leaves one file and one row.
- `asset_path`: `Some` only when the row and the file both exist.
- `open` is `open_with(dir, MIGRATIONS, SCHEMA_VERSION)` with `MIGRATIONS` empty in this phase. `open_with`: stored version above `target` gives `NewerSchema` before anything is written. Stored version below `target`: copy `project.db` to `project.db.backup-v{stored}`, then run each later migration and update `schema_version` in one transaction.

- [ ] **Step 1: Write the failing tests:**

```rust
// tests/spec_sync.rs
#[test] fn hand_edit_is_reported_then_applied_as_one_undoable_step() {
    let (dir, mut s) = fresh();                               // helper: tempdir + create
    assert!(matches!(s.spec_status().unwrap(), SpecStatus::InSync));
    let path = dir.join("video.spec.md");
    let edited = std::fs::read_to_string(&path).unwrap().replace("Inside a sub-zero dry-room lab", "Inside a freezing lab");
    std::fs::write(&path, edited).unwrap();
    drop(s);
    let mut s = ProjectStore::open(&dir).unwrap();
    assert_eq!(s.revision(), 0);                              // open changed nothing
    assert!(matches!(s.spec_status().unwrap(), SpecStatus::ChangedOnDisk));
    s.apply_spec_from_disk().unwrap();
    assert!(s.project().sequence.scenes[0].narration.starts_with("Inside a freezing lab"));
    assert!(matches!(s.spec_status().unwrap(), SpecStatus::InSync));
    assert!(s.undo().unwrap());
    assert!(s.project().sequence.scenes[0].narration.starts_with("Inside a sub-zero"));
}
#[test] fn invalid_or_missing_spec_leaves_the_project_untouched() {
    let (dir, s) = fresh(); let before = s.project().clone(); drop(s);
    std::fs::write(dir.join("video.spec.md"), "---\ntitle: [broken\n---\n").unwrap();
    let mut s = ProjectStore::open(&dir).unwrap();
    assert!(matches!(s.spec_status().unwrap(), SpecStatus::InvalidOnDisk(_)));
    assert!(matches!(s.apply_spec_from_disk(), Err(StoreError::Spec(_))));
    assert_eq!(s.project(), &before); assert_eq!(s.revision(), 0);
    std::fs::remove_file(dir.join("video.spec.md")).unwrap();
    assert!(matches!(s.spec_status().unwrap(), SpecStatus::Missing));
}
// tests/assets.rs
#[test] fn import_is_content_addressed_and_idempotent() {
    let (dir, mut s) = fresh();
    let src = dir.parent().unwrap().join("clip one.bin");
    std::fs::write(&src, vec![7u8; 300_000]).unwrap();        // spans several 64 KiB chunks
    let h1 = s.import_asset(&src, AssetOrigin::Imported { original_path: src.display().to_string() }).unwrap();
    let h2 = s.import_asset(&src, AssetOrigin::Imported { original_path: "again".into() }).unwrap();
    assert_eq!(h1, h2);
    let stored = s.asset_path(&h1).unwrap();
    assert!(stored.starts_with(dir.join("media")));
    assert_eq!(std::fs::read(&stored).unwrap().len(), 300_000);
    assert_eq!(count_files(&dir.join("media")), 1);           // no leftovers
}
#[test] fn failed_import_leaves_nothing_behind() {
    let (dir, mut s) = fresh();
    let err = s.import_asset(&dir.join("does-not-exist.mp4"), AssetOrigin::Imported { original_path: "x".into() });
    assert!(matches!(err, Err(StoreError::Io(_))));
    assert_eq!(count_files(&dir.join("media")), 0);
}
#[test] fn snapshot_restore_is_undoable_and_summarised() {
    let (_dir, mut s) = fresh();
    let snap = s.create_snapshot("v1 · first cut").unwrap();
    s.apply(Command::SetCamera { scene: SceneId::new("scene_02"), camera_rig: "birds_eye_18mm".into() }, 0).unwrap();
    assert_eq!(s.snapshots().unwrap()[0].summary, "1 camera change");
    s.restore_snapshot(&snap.id).unwrap();
    assert_eq!(s.project().sequence.scenes[1].camera_rig, "closeup_85mm");
    assert!(s.undo().unwrap());
    assert_eq!(s.project().sequence.scenes[1].camera_rig, "birds_eye_18mm");
}
// src/migrate.rs, #[cfg(test)] module
#[test] fn newer_project_is_refused_untouched() {
    let (dir, s) = fresh(); drop(s);
    set_schema_version(&dir, 99);                             // helper: UPDATE meta
    let bytes_before = std::fs::read(dir.join("project.db")).unwrap();
    assert!(matches!(ProjectStore::open(&dir), Err(StoreError::NewerSchema { found: 99, supported: 1 })));
    assert_eq!(std::fs::read(dir.join("project.db")).unwrap(), bytes_before);
}
#[test] fn older_project_is_backed_up_then_migrated() {
    let (dir, s) = fresh(); drop(s);
    let m = [Migration { to_version: 2, sql: "ALTER TABLE assets ADD COLUMN note TEXT" }];
    let s = ProjectStore::open_with(&dir, &m, 2).unwrap();
    assert!(dir.join("project.db.backup-v1").is_file());
    assert_eq!(s.project().sequence.scenes.len(), 4);
    assert!(ProjectStore::open_with(&dir, &m, 2).is_ok());    // second open: nothing to do
}
```

- [ ] **Step 2: Run** `cargo test -p studio-store` — expected: compile failure.
- [ ] **Step 3: Implement** the four modules.
- [ ] **Step 4: Run** — expected: 14 passed in `studio-store`.
- [ ] **Step 5: Commit** "studio-store: spec sync, assets, snapshots, schema versions".

---

### Task 10: Secrets (`studio-secrets`)

**Files:** Create `crates/studio-secrets/{Cargo.toml,src/lib.rs,src/secret.rs,src/memory.rs,src/keychain.rs,src/redact.rs}`

**Interfaces — Produces:**

```rust
pub struct Secret(/* private String */);            // no Serialize, no Clone; zeroed on drop is not required in this phase
impl Secret { pub fn new(value: String) -> Secret; pub fn expose(&self) -> &str; }
// Debug and Display both print exactly "[redacted]"
#[derive(Debug, thiserror::Error)] pub enum SecretError { Unavailable(String), Denied(String) }
pub trait SecretStore: Send + Sync {
    fn get(&self, name: &str) -> Result<Option<Secret>, SecretError>;
    fn set(&self, name: &str, value: Secret) -> Result<(), SecretError>;
    fn delete(&self, name: &str) -> Result<(), SecretError>;      // deleting an absent secret is Ok
}
pub struct MemoryStore;      // Default; for tests
pub struct KeychainStore;    // KeychainStore::new(); service = studio_brand::KEYCHAIN_SERVICE; account = name
pub struct Redactor;         // Default
impl Redactor {
    pub fn register(&mut self, secret: &Secret);     // values shorter than 8 chars are ignored
    pub fn redact(&self, text: &str) -> String;
}
```

`Redactor::redact` replaces every registered value, and independently every match of these patterns, with `[redacted]`: `AIza[0-9A-Za-z_-]{35}` (Google API keys); `sk-[A-Za-z0-9_-]{20,}`; `Bearer [A-Za-z0-9._~+/=-]{16,}`; and the value part of `x-goog-api-key: …` up to end of line, case-insensitive. Implement with plain string scanning or the `regex` crate (add it to workspace dependencies if used).

`KeychainStore` uses the `keyring` crate's entry API for the macOS Keychain; read the crate's 4.x documentation on docs.rs before writing it, since the API changed between major versions.

- [ ] **Step 1: Write the failing tests** in the respective modules:

```rust
#[test] fn secret_never_prints() {
    let s = Secret::new("AIzaSyA-very-secret-value-0123456789abcd".into());
    assert_eq!(format!("{s:?}"), "[redacted]");
    assert_eq!(format!("{s}"), "[redacted]");
    assert_eq!(s.expose().len(), 40);
}
#[test] fn memory_store_round_trips() {
    let m = MemoryStore::default();
    assert!(m.get("gemini").unwrap().is_none());
    m.set("gemini", Secret::new("value-12345".into())).unwrap();
    assert_eq!(m.get("gemini").unwrap().unwrap().expose(), "value-12345");
    m.delete("gemini").unwrap(); m.delete("gemini").unwrap();
    assert!(m.get("gemini").unwrap().is_none());
}
#[test] fn redactor_removes_registered_values_and_known_shapes() {
    let mut r = Redactor::default();
    r.register(&Secret::new("my-private-token-xyz".into()));
    r.register(&Secret::new("short".into()));
    let line = "GET ?k=my-private-token-xyz key AIzaSyA1234567890abcdefghijklmnopqrstuvw x-goog-api-key: abc123 short";
    let out = r.redact(line);
    assert!(!out.contains("my-private-token-xyz"));
    assert!(!out.contains("AIzaSyA1234567890"));
    assert!(!out.contains("abc123"));
    assert!(out.contains("short"));
    assert_eq!(r.redact("nothing secret here"), "nothing secret here");
}
#[test] #[ignore = "touches the real macOS Keychain; run by hand with --ignored"]
fn keychain_round_trips() {
    let k = KeychainStore::new();
    k.set("phase0-selftest", Secret::new("selftest-value-123".into())).unwrap();
    assert_eq!(k.get("phase0-selftest").unwrap().unwrap().expose(), "selftest-value-123");
    k.delete("phase0-selftest").unwrap();
    assert!(k.get("phase0-selftest").unwrap().is_none());
}
```

- [ ] **Step 2: Run** `cargo test -p studio-secrets` — expected: compile failure.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `cargo test -p studio-secrets` — expected: 3 passed, 1 ignored. Then, once, `cargo test -p studio-secrets -- --ignored` — expected: 1 passed (macOS may ask to allow Keychain access).
- [ ] **Step 5: Commit** "studio-secrets: keychain store and redaction".

---

### Task 11: Spike 1 — preview path and timeline density (throwaway)

**Files:** `spikes/preview/` (its own `Cargo.toml`, not a workspace member); output `docs/decisions/2026-11-preview-path.md`

No tests, no review; this code is deleted or left unreferenced. Time-box: two working sessions.

- [ ] **Step 1:** Read the current Dioxus 0.7 desktop documentation for: serving bytes to the web view through a custom protocol or asset handler; evaluating script in the web view; and embedding or overlaying a native surface.
- [ ] **Step 2:** Build a Dioxus desktop window with a 960×540 preview area. A Rust function draws frame `n` with `tiny-skia` (moving gradient, a scaled image, one line of text) into an RGBA buffer.
- [ ] **Step 3:** Candidate A: deliver frames to a `<canvas>` in the web view (custom protocol fetch per frame, raw RGBA or lightly compressed). Measure frames per second and dropped frames over 30 seconds, and process memory.
- [ ] **Step 4:** Candidate B: draw the same frames on a native `wgpu` surface placed in the window beside or under the web view. Same measurements.
- [ ] **Step 5:** In the same window render a timeline of 200 scene blocks with roving keyboard focus (arrow keys move, modified arrows nudge). Record input latency by eye and with a timestamp log; check VoiceOver reads each block's name and position.
- [ ] **Step 6:** Write the decision note: numbers for A and B, which meets "one compositor, at least 24 frames per second at 960×540 on an Apple M4", what the chosen path costs, and whether Dioxus handled the dense timeline. Add the decision to the decision log.
- [ ] **Step 7: Commit** the note (and the spike folder) as "Spike: preview path decision".

---

### Task 12: Spike 2 — packaging FFmpeg (throwaway)

**Files:** `spikes/ffmpeg/` (`build.sh`, notes); output `docs/decisions/2026-11-ffmpeg-packaging.md`

Needs the owner's go-ahead before Step 2: it downloads the FFmpeg source archive (about 10–15 MB) from ffmpeg.org.

- [ ] **Step 1:** Record `ffmpeg -version` and `ffmpeg -buildconf` for the Homebrew build already installed, to show whether it includes GPL parts (it cannot be shipped if so).
- [ ] **Step 2:** `spikes/ffmpeg/build.sh` builds FFmpeg from source for arm64 macOS with no `--enable-gpl` and no `--enable-nonfree`, with VideoToolbox and AudioToolbox enabled and only the decoders, demuxers, muxers and filters a first release needs (H.264, HEVC, ProRes, AAC, MP3, PCM, PNG, JPEG, WebP; MP4, MOV, WAV, image2; scale, format, aresample, loudnorm). Output: `ffmpeg` and `ffprobe` binaries.
- [ ] **Step 3:** Verify: `ffmpeg -L` reports LGPL; binary sizes; `ffmpeg -f lavfi -i testsrc2=size=1920x1080:rate=24 -f lavfi -i sine -t 10 -c:v h264_videotoolbox -c:a aac_at out.mp4` succeeds; `ffprobe -show_streams out.mp4` shows H.264 and AAC; encode speed relative to real time.
- [ ] **Step 4:** Measure helper overhead: time to spawn `ffprobe` on a file, and throughput when piping 1920×1080 RGBA frames into `ffmpeg` on standard input.
- [ ] **Step 5:** Write the decision note: build flags, licence result, sizes, speeds, how the binaries will be signed and placed inside the app bundle, and anything that still needs a qualified legal check (codec patents). Add the decision to the decision log.
- [ ] **Step 6: Commit** the note and script as "Spike: FFmpeg packaging decision".

---

### Task 13: Phase exit check

- [ ] **Step 1:** Run `scripts/check.sh` from a clean `cargo clean`. Expected: every stage passes.
- [ ] **Step 2:** Run `cargo test --workspace -- --ignored` once for the Keychain test.
- [ ] **Step 3:** Write `docs/phases/phase-0-exit.md` with one line per exit criterion from the design and the test that proves it:

| Criterion (design, section 11) | Proof |
|---|---|
| Prototype's core tests pass in Rust | The mapping table above; test names from Tasks 2–7 |
| A project can be created, edited by commands, closed, reopened | `create_then_reopen_restores_state` |
| Undo works across restart | `undo_and_redo_survive_a_restart` |
| Spike 1 and Spike 2 decided | The two decision notes |

- [ ] **Step 4:** Add D-080 to D-089 and the two spike decisions to `docs/decisions/decision-log.md`.
- [ ] **Step 5: Commit** "Phase 0 exit check".

---

## Self-review notes

- **Spec coverage.** Design 7.1 (Tasks 2–5), 7.2 (Tasks 8–9), 7.2a (Tasks 6–9), naming (Task 1), 8.2 secrets and file access (Tasks 9–10), 8.5 reliability (Tasks 8–9), section 10 process (Task 1), phase 0 spikes (Tasks 11–12). Not in this phase by design: free-track commands (phase 3), real word timings (phase 1), scheduler (phase 5), memory and performance measurements (need the renderer; phase 1).
- **Type consistency.** `Flicks`, `SceneId`, `Command`, `Applied`, `VideoSpec`, `ProjectStore` are used with the same names and signatures in every task that consumes them.
- **Known limitation carried forward.** D-089: YAML comments in the spec's front matter are lost when the app rewrites the file.
