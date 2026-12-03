# Phase 1 — Headless End-to-End Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task, inline, with no subagents (owner's instruction, D-097). Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** One command turns a spec file into a 60 to 90 second 1080p MP4, landscape and vertical, with generated pictures, camera moves, voiceover, music, captions and measured loudness; the same command on a 10-minute spec with stand-in providers stays inside the memory targets.

**Architecture:** Eight new crates on top of phase 0. The picture and sound path (`studio-media`, `studio-render`, `studio-audio`, `studio-export`) is synchronous: threads, helper processes, bounded queues, no async runtime. The paid path (`studio-providers`, `studio-jobs`, `studio-pipeline`) is async on tokio because it waits on the network. `studio-cli` is the only front end. Everything is built and proven with stand-in providers first; Gemini is wired in after a full video already comes out the other end.

**Tech Stack:** Rust 1.98.1, edition 2024. New: `tokio` 1.54, `reqwest` 0.13 (rustls, no OpenSSL), `async-trait` 0.1, `futures` 0.3, `tiny-skia` 0.12, `cosmic-text` 0.19, `ebur128` 0.1.11, `hound` 3.5, `lru` 0.19, `clap` 4.6, `rpassword` 7.5, `base64` 0.23, `url` 2.5, `jiff` 0.2. Tests: `wiremock` 0.6, `assert_cmd` 2.2. Helper: FFmpeg 8.0.1 built by `tools/ffmpeg/build.sh` (LGPL, D-098).

**Spec:** [2026-11-11-opuscraft-rust-engine-design.md](../specs/2026-11-11-opuscraft-rust-engine-design.md), sections 6, 7.1, 7.3–7.7, 7.9, 7.11, 8.1, 8.2, 8.5, 8.6, 8.7, 11. Decisions: [decision-log.md](../../decisions/decision-log.md). Provider facts: [06-ai-model-landscape.md](../../research/06-ai-model-landscape.md).

## Global Constraints

Everything in the phase 0 plan's Global Constraints still holds. Added for this phase:

- Money is `Micros(i64)`: millionths of a US dollar. No `f32`/`f64` money anywhere.
- Time is `Flicks`. Inside the compositor a scene's progress may be turned into `f64` for drawing only; it is never stored or compared.
- No media travels as base64 or bytes inside project state. A provider writes its result to a file; the file is imported as an asset; the project holds the hash.
- Model names, prices and limits appear only in `data/providers/*.toml`. Prompt wording appears only in `data/prompts/`. Camera moves, caption style, audio levels and export presets appear only in `data/*.toml`.
- A secret is read only through `studio_secrets::SecretStore`. Every log line and every error shown to a person passes through `Redactor`.
- Outbound HTTP goes only to hosts named in a provider file. Redirects are not followed.
- FFmpeg and ffprobe are run only by `studio-media`, as argument lists (never through a shell), each with a time limit. The helper is never taken from `PATH`.
- Model output is data: parsed against a schema, never executed, never used as a file name or path.
- Every finished file is written under a temporary name in the same folder and renamed. A cancelled or failed export leaves nothing under the final name.
- Output dimensions are even.
- Tests never touch the network and never spend money. Tests that do are `#[ignore]` and also require `STUDIO_LIVE=1`.
- Spend limits while building: project cap $2.00, day cap $5.00, and no more than **$5.00 in total for this phase** out of the owner's $20.
- The builder never types, reads or prints the API key. The owner adds it with `studio key set gemini` in their own terminal.
- Each task ends with `scripts/check.sh` passing and a commit on branch `phase-1-headless`. Nothing is pushed.

## Needs the owner's go-ahead

1. **Font download.** Inter and Noto Sans Devanagari (both SIL Open Font Licence), about 3 MB, from their official GitHub releases, checksums pinned (Task 5). Without it, captions would use this Mac's system fonts, which cannot be shipped and would make picture tests machine-specific.
2. **The key and the spend.** Before Task 13's live checks (about $0.15) and Task 16's real videos (about $0.75 each), the owner runs `studio key set gemini`. macOS will ask to allow Keychain access each time the binary is rebuilt.

## Plan-level decisions (added to the decision log as D-102 to D-116)

| ID | Decision | Why |
|---|---|---|
| D-102 | The picture and sound path is synchronous; only providers, jobs and the pipeline are async (tokio) | Rendering is CPU and pipes; an async runtime there adds nothing and hides back-pressure |
| D-103 | `studio-pipeline` starts now with only the ungated production steps (estimate, generate, render). Gates and schedule arrive in phase 5 as planned | "One command" needs an orchestrator the desktop app can reuse; putting it in the command-line tool would have to be moved later |
| D-104 | Six new commands: `SetScenePicture`, `SetSceneVoice`, `AddTrack`, `RemoveTrack`, `AddClip`, `RemoveClip`. None reopens script approval | Generated media must enter the project through undoable commands like everything else |
| D-105 | Word timings belong to the voice asset (table `transcripts`), not to project state. The renderer falls back to the estimate from phase 0 | A transcript is a fact about a sound file; it must not bloat undo history |
| D-106 | Stills are decoded by the FFmpeg helper, not in-process | Design 8.2: generated and imported files are untrusted |
| D-107 | Text is drawn with bundled fonts (Inter, Noto Sans Devanagari). A caption with a character no bundled font covers raises a warning | Same pixels on every machine; a sold product cannot ship Apple's fonts |
| D-108 | Music is ducked according to where voice clips sit on the timeline, not by analysing the sound | Deterministic and works on a stream |
| D-109 | Loudness: measure the whole mix, then apply one gain, limited so the true peak stays at or below −1 dBTP. No limiter. The report shows what was measured | A very dynamic mix may land below target; the design says to show the measurement, not the setting |
| D-110 | `VideoGenerator` is not defined yet. Phase 1 video is stills with camera moves; generated clips arrive in phase 3 | An interface with no implementation and no caller is a guess |
| D-111 | The vertical version crops around the centre of each picture. A per-scene focus point waits for a screen to set it on | Nothing in phase 1 can set it |
| D-112 | A job is one provider call or one export. Its idempotency key is the SHA-256 of capability, model, prompt version and the canonical request. A succeeded job with the same key is reused at no cost | Makes `run` safely repeatable after an interruption, which is also how resuming works |
| D-113 | A daily spend ledger lives outside projects, in the user's application-support folder | The day cap must hold across projects |
| D-114 | Estimates use the higher, post-change prices already announced | An estimate may be too high, never too low |
| D-115 | Transcribing audio longer than 30 minutes is refused with a plain reason; cutting and stitching waits for phase 4 | Phase 1 transcribes one scene's voice at a time |
| D-116 | The FFmpeg recipe moves from `spikes/ffmpeg/` to `tools/ffmpeg/`; tests refuse a helper built with GPL or "nonfree" parts (D-101) | It is no longer an experiment |

## Review Focus

1. **A provider answers with something other than what was asked** — an HTML error page, an empty body, a truncated or mislabelled image or sound file. The job fails with a plain reason, nothing is imported, the scene keeps what it had. Tests in Tasks 3, 10 and 13.
2. **The run is interrupted** — Ctrl-C or a crash during generation or export. Running it again pays nothing for finished items and leaves no half-written file under a final name. Tests in Tasks 7, 9 and 11.
3. **Narration in Devanagari, with emoji, or with one very long word** — captions wrap inside the safe zone, nothing panics, and an uncovered character is reported rather than drawn as an empty box. Test in Task 5.
4. **The estimate crosses a cap, or the provider keeps answering "slow down"** — the run stops and asks before spending; retries are bounded and wait as told. Tests in Task 9.
5. **Awkward media** — a portrait picture in a landscape frame, a picture with odd dimensions, a scene with no narration, a voice shorter than the minimum scene or longer than the maximum. The frame is always filled, sizes stay even, scene length stays in range. Tests in Tasks 4 and 10.

Also covered where it belongs: project paths with spaces and non-ASCII characters handed to FFmpeg (Task 3); a model name that no longer exists (Task 13).

## File Structure

```
tools/ffmpeg/build.sh                     (moved from spikes/ffmpeg)
tools/fonts/fetch.sh    assets/fonts/{Inter,NotoSansDevanagari}/…  OFL.txt
data/cameras.toml  captions.toml  audio.toml  presets.toml
data/providers/gemini.toml    data/prompts/{image,music,research,storyboard}.v1.txt
samples/batteries-80s.video.spec.md       (12 scenes, about 80 s)
crates/studio-core/     src/money.rs (new); command.rs, apply.rs, model.rs, validate.rs (extended)
crates/studio-store/    src/{jobs,transcripts,probes}.rs (new); schema.rs, migrate.rs (extended)
crates/studio-data/     src/lib.rs            loads and validates everything under data/
crates/studio-media/    src/{lib,locate,process,probe,still,audio}.rs
crates/studio-render/   src/{lib,geometry,camera,picture,cache,text,captions,callout,cpu}.rs  tests/reference/*.png
crates/studio-audio/    src/{lib,plan,mixer,duck,loudness}.rs
crates/studio-export/   src/{lib,preset,pump,encode,check,subtitles}.rs
crates/studio-providers/ src/{lib,types,error,fake}.rs  src/gemini/{mod,http,image,speech,transcribe,music,text,models}.rs
                         tests/fixtures/gemini/*.json
crates/studio-jobs/     src/{lib,key,runner,retry,caps,ledger,events,log}.rs
crates/studio-pipeline/ src/{lib,estimate,generate,render,prompts,research}.rs
crates/studio-cli/      src/{main,args,output,commands/*.rs}   tests/e2e.rs
docs/provider-notes/gemini.md    docs/phases/phase-1-exit.md
```

`studio-data` is new and small: one crate that embeds the `data/` files with `include_str!`, parses them into typed tables, and fails loudly on a bad file. It is what later becomes `studio-library`.

---

### Task 1: Core additions — money, clip levels, six commands

**Files:** Create `crates/studio-core/src/money.rs`. Modify `model.rs`, `command.rs`, `apply.rs`, `validate.rs`, `lib.rs`, `tests/properties.rs`, `tests/timeline_ops.rs`.

**Interfaces — Produces:**

```rust
// money.rs
pub struct Micros(pub i64);                       // Copy, Ord, Add, Sum, serde as integer
impl Micros { pub const ZERO: Micros; pub fn from_dollars(text: &str) -> Option<Micros>; }
impl Display for Micros                          // "$0.0504", "$12.00"; at least 2 decimals, at most 4

// model.rs — Clip gains three fields, all #[serde(default)]
pub gain_millibel: i32,      // hundredths of a decibel; 0 = unchanged
pub fade_in: Flicks,
pub fade_out: Flicks,

// command.rs
SetScenePicture { scene: SceneId, picture: Option<AssetHash> },
SetSceneVoice   { scene: SceneId, voice: Option<AssetHash> },
AddTrack    { index: usize, track: Track },
RemoveTrack { track: TrackId },
AddClip     { track: TrackId, clip: Clip },
RemoveClip  { track: TrackId, clip: ClipId },
// EditError gains TrackNotFound(TrackId), ClipNotFound(ClipId)

// validate.rs — ProblemKind gains
MissingPicture,   // Blocking
MissingVoice,     // Blocking when the scene has narration; not raised when it has none
```

- [ ] **Step 1: Write the failing tests**

```rust
// money.rs
#[test] fn money_parses_and_prints() {
    assert_eq!(Micros::from_dollars("0.0504"), Some(Micros(50_400)));
    assert_eq!(Micros::from_dollars("$2"), Some(Micros(2_000_000)));
    assert_eq!(Micros::from_dollars("1.2345678"), None);        // more precision than a micro
    assert_eq!(Micros::from_dollars("-1"), None);
    assert_eq!(Micros(50_400).to_string(), "$0.0504");
    assert_eq!(Micros(12_000_000).to_string(), "$12.00");
}
// tests/timeline_ops.rs
#[test] fn picture_and_voice_are_set_and_undone() { /* apply SetScenePicture(Some(h)); inverse restores None; neither touches_script; same value again → NoChange */ }
#[test] fn tracks_and_clips_are_added_and_removed() { /* AddTrack at index 0; AddClip; duplicate clip id → DuplicateId; RemoveTrack with clips inverts to AddTrack carrying them; unknown ids → TrackNotFound / ClipNotFound; index past the end → IndexOutOfRange */ }
#[test] fn a_scene_without_a_picture_blocks_and_one_without_narration_needs_no_voice() { /* validate() */ }
#[test] fn old_clips_without_levels_still_load() { /* JSON lacking the three new fields deserialises with zeros */ }
```

Extend the command generator in `tests/properties.rs` with the six new commands; the four existing properties must hold unchanged.

- [ ] **Step 2: Run** `cargo test -p studio-core` — Expected: FAIL, `Micros` and the new variants not found.
- [ ] **Step 3: Implement.** Clips in a track stay sorted by `start`, then id. `RemoveTrack` inverts to `AddTrack` at the same index with the whole track. `seed_project()` is unchanged and now raises blocking `MissingPicture` problems. Add `testing::seed_project_with_media()`, which fills pictures and voices with fixed made-up hashes, and point the existing test `seed_project_has_no_blocking_problems` at it.
- [ ] **Step 4: Run** `cargo test -p studio-core` — Expected: PASS.
- [ ] **Step 5:** `scripts/check.sh`, then commit `studio-core: money, clip levels, media and track commands`.

---

### Task 2: Store format 2 — jobs, transcripts, probes, research

**Files:** Create `crates/studio-store/src/{jobs,transcripts,probes}.rs`, `tests/jobs.rs`. Modify `schema.rs`, `migrate.rs`, `lib.rs`, `tests/common/mod.rs`.

**Interfaces — Consumes:** `Micros`, `WordCue`, `AssetHash`, `Migration`. **Produces:**

```rust
pub const SCHEMA_VERSION: u32 = 2;
pub enum JobState { Queued, Running, WaitingForApproval, Succeeded, Failed, Cancelled }   // serde snake_case
pub struct JobRow {
    pub id: String, pub kind: String, pub state: JobState, pub idempotency_key: String,
    pub request_json: String, pub result_json: Option<String>, pub error: Option<String>,
    pub attempts: u32, pub provider: String, pub model: String, pub prompt_version: String,
    pub estimated: Micros, pub actual: Option<Micros>,
    pub created_at_ms: i64, pub started_at_ms: Option<i64>, pub finished_at_ms: Option<i64>,
}
pub enum TranscriptSource { Transcribed, Estimated }
impl ProjectStore {
    pub fn put_job(&mut self, row: &JobRow) -> Result<(), StoreError>;            // insert or replace by id
    pub fn job(&self, id: &str) -> Result<Option<JobRow>, StoreError>;
    pub fn jobs(&self) -> Result<Vec<JobRow>, StoreError>;                        // oldest first
    pub fn succeeded_job_with_key(&self, key: &str) -> Result<Option<JobRow>, StoreError>;
    pub fn requeue_interrupted_jobs(&mut self) -> Result<u32, StoreError>;         // Running → Queued
    pub fn committed_spend(&self) -> Result<Micros, StoreError>;                   // actual of Succeeded + estimated of Running
    pub fn put_transcript(&mut self, voice: &AssetHash, cues: &[WordCue], source: TranscriptSource) -> Result<(), StoreError>;
    pub fn transcript(&self, voice: &AssetHash) -> Result<Option<(Vec<WordCue>, TranscriptSource)>, StoreError>;
    pub fn put_probe_json(&mut self, asset: &AssetHash, json: &str) -> Result<(), StoreError>;
    pub fn probe_json(&self, asset: &AssetHash) -> Result<Option<String>, StoreError>;
    pub fn put_research_json(&mut self, json: &str) -> Result<(), StoreError>;     // one row, replaced each time; used in Task 14
    pub fn research_json(&self) -> Result<Option<String>, StoreError>;
    pub fn cache_dir(&self) -> PathBuf;  pub fn renders_dir(&self) -> PathBuf;  pub fn logs_dir(&self) -> PathBuf;
}
```

- [ ] **Step 1: Write the failing tests** (`tests/jobs.rs`)

```rust
#[test] fn a_format_1_project_is_upgraded_with_a_backup_and_keeps_its_history() { /* build a v1 folder from a checked-in fixture database; open; revision and undo still work; project.db.backup-v1 exists; jobs() is empty */ }
#[test] fn jobs_round_trip_and_are_found_by_key_only_when_succeeded() {}
#[test] fn interrupted_jobs_are_requeued_and_committed_spend_counts_running_estimates() {
    /* Succeeded actual 50_400 + Running estimated 3_000 + Failed estimated 80_000 → Micros(53_400) */ }
#[test] fn transcripts_probes_and_research_round_trip_and_do_not_change_the_revision() {}
```

Check in the fixture `tests/fixtures/v1/` (a format-1 `project.db` and its `video.spec.md`). Make it once with the phase 0 code: check out commit `fd888c3` into a temporary git worktree, create a project from the prototype spec there, apply two edits, copy the two files out, remove the worktree.

- [ ] **Step 2: Run** `cargo test -p studio-store` — Expected: FAIL, `put_job` not found.
- [ ] **Step 3: Implement.** One `Migration { to_version: 2, sql }` adding tables `jobs` (index on `idempotency_key`), `transcripts`, `asset_probe`, `research`. New projects are created directly at format 2. None of the new methods touches `revision` or history.
- [ ] **Step 4: Run** `cargo test -p studio-store` — Expected: PASS, including the three existing migration tests.
- [ ] **Step 5:** `scripts/check.sh`; commit `studio-store: format 2 with jobs, transcripts and probes`.

---

### Task 3: `studio-data` and `studio-media` — the helper process

**Files:** Move `spikes/ffmpeg/build.sh` → `tools/ffmpeg/build.sh` (update `.gitignore`, both decision notes' paths). Create `crates/studio-data/`, `crates/studio-media/`, `data/presets.toml`. Modify `scripts/check.sh` (fail early with the build command if `tools/ffmpeg/out/bin/ffmpeg` is missing), root `Cargo.toml`.

**Interfaces — Produces:**

```rust
// studio-media
pub struct Limits { pub probe: Duration /*10 s*/, pub still: Duration /*30 s*/, pub max_file_bytes: u64 /*20 GiB*/, pub max_pixels: u64 /*8192×8192*/ }
pub struct Ffmpeg { /* paths, limits */ }
impl Ffmpeg {
    pub fn locate() -> Result<Ffmpeg, MediaError>;      // 1. STUDIO_FFMPEG_DIR  2. beside the running executable  3. <workspace>/tools/ffmpeg/out/bin (debug builds only). Never PATH.
    pub fn at(dir: &Path, limits: Limits) -> Result<Ffmpeg, MediaError>;   // refuses a build configured with --enable-gpl or --enable-nonfree
    pub fn probe(&self, file: &Path) -> Result<Probe, MediaError>;
    pub fn decode_still(&self, file: &Path, max_edge: u32) -> Result<Picture, MediaError>;   // scaled down to fit max_edge, never up
    pub fn decode_audio(&self, file: &Path) -> Result<AudioStream, MediaError>;             // impl Read: f32 little-endian, 48 kHz, stereo, interleaved
    pub fn command(&self) -> std::process::Command;      // for studio-export; stdin/stdout piped, stderr captured
    pub fn test_picture(&self, out: &Path, width: u32, height: u32) -> Result<(), MediaError>;   // PNG test card
    pub fn test_tone(&self, out: &Path, length: Flicks, hz: u32) -> Result<(), MediaError>;       // WAV
}
pub enum MediaKind { Still, Video, Audio }
pub struct Probe { pub kind: MediaKind, pub codec: String, pub width: Option<u32>, pub height: Option<u32>, pub duration: Option<Flicks>, pub channels: Option<u32>, pub sample_rate: Option<u32> }   // Serialize + Deserialize
pub struct Picture { pub width: u32, pub height: u32, pub rgba: Vec<u8> }     // opaque, 4 bytes per pixel
pub enum MediaError { HelperMissing(String), HelperNotShippable(String), NotMedia(String), TooLarge(String), TimedOut(&'static str), Failed(String), Io(std::io::Error) }

// studio-data
pub struct Data { pub cameras: CameraTable, pub captions: CaptionStyle, pub audio: AudioLevels, pub presets: Vec<ExportPreset>, pub prompts: Prompts, pub gemini: ProviderFile }
pub fn load() -> Result<Data, DataError>;                // embedded files; each later task adds its table and its own validation
pub struct ExportPreset { pub name: String, pub width: u32, pub height: u32, pub aspect: Aspect, pub video_kbps: u32, pub audio_kbps: u32 }
```

`data/presets.toml`: `landscape-1080` 1920×1080 8000/192, `landscape-2160` 3840×2160 35000/192, `vertical-1080` 1080×1920 8000/192, and two quick drafts that the tests also use: `draft-360` 640×360 1000/128, `draft-360-vertical` 360×640 1000/128.

- [ ] **Step 1: Write the failing tests** (`crates/studio-media/tests/helper.rs`; a shared `fn ffmpeg()` calls `Ffmpeg::locate()` and panics with the build command if missing — it never skips)

```rust
#[test] fn probes_a_picture_a_tone_and_rejects_a_text_file() { /* test_picture 641×360 → Still 641×360; test_tone 2 s → Audio, duration within 1 ms of 2 s; a .png containing "<html>" → NotMedia; a missing file → Io */ }
#[test] fn a_still_is_decoded_and_scaled_down_never_up() { /* 2000×1000 with max_edge 1000 → 1000×500, rgba.len()==1000*500*4; 100×50 with max_edge 1000 stays 100×50 */ }
#[test] fn audio_is_streamed_as_48k_stereo_float() { /* 1 s mono 24 kHz tone → 48_000*2*4 bytes ±1 frame; peak about the tone's level */ }
#[test] fn paths_with_spaces_and_non_ascii_work() { /* "प्रकल्प one/ध्वनी file.wav" */ }
#[test] fn a_helper_that_never_answers_is_killed() { /* Ffmpeg::at(dir with a shell script named ffmpeg that sleeps 60) with probe limit 200 ms → TimedOut within 2 s */ }
#[test] fn a_gpl_helper_is_refused() { /* fake ffmpeg script printing a configuration with --enable-gpl → HelperNotShippable */ }
#[test] fn a_file_over_the_size_limit_is_refused_before_the_helper_starts() {}
// studio-data
#[test] fn presets_load_and_have_even_sizes() {}
```

- [ ] **Step 2: Run** `cargo test -p studio-media -p studio-data` — Expected: FAIL, crates empty.
- [ ] **Step 3: Implement.** One private `run(cmd, limit) -> Output` that reads stdout on a thread and kills the child at the deadline. `probe` calls ffprobe with `-of json`; a file with no decodable stream is `NotMedia`. `decode_audio` returns a reader that owns the child and kills it on drop.
- [ ] **Step 4: Run** the same command — Expected: PASS.
- [ ] **Step 5:** `scripts/check.sh`; commit `studio-media: FFmpeg helper with limits; studio-data`.

---

### Task 4: `studio-render` — pictures and camera moves

**Files:** Create `crates/studio-render/src/{lib,geometry,camera,picture,cache,cpu}.rs`, `tests/frames.rs`, `tests/reference/`, `data/cameras.toml`. Modify `studio-data`.

**Interfaces — Consumes:** `Picture`, `Project`, `Aspect`, `WordCue`. **Produces:**

```rust
pub struct FrameSize { pub width: u32, pub height: u32 }           // new() rounds down to even, minimum 2
pub struct Frame { pub size: FrameSize, pub rgba: Vec<u8> }        // opaque
pub struct Target { pub size: FrameSize, pub aspect: Aspect, pub guides: bool }
pub trait PictureSource: Send + Sync { fn picture(&self, asset: &AssetHash) -> Result<Arc<Picture>, RenderError>; }
pub struct RenderInputs<'a> { pub project: &'a Project, pub cues: &'a BTreeMap<SceneId, Vec<WordCue>>, pub pictures: &'a dyn PictureSource }
pub trait Compositor: Send + Sync { fn frame(&self, inputs: &RenderInputs<'_>, at: Flicks, target: &Target) -> Result<Frame, RenderError>; }
pub struct CpuCompositor;  impl CpuCompositor { pub fn new(data: &Data) -> Result<CpuCompositor, RenderError>; }
pub struct PictureCache;   impl PictureCache { pub fn new(byte_budget: usize, load: Box<dyn Fn(&AssetHash) -> Result<Picture, RenderError> + Send + Sync>) -> PictureCache; pub fn bytes(&self) -> usize; }   // implements PictureSource; least-recently-used
pub enum RenderError { PictureUnavailable(AssetHash, String), Font(String), OutOfRange }

// studio-data
pub struct CameraMove { pub start: View, pub end: View, pub ease: Ease }
pub struct View { pub scale: f32 /* ≥ 1.0, relative to just covering the frame */, pub x: f32, pub y: f32 /* centre, 0..1 of the picture */ }
pub enum Ease { Linear, InOut }
impl CameraTable { pub fn get(&self, rig: &str) -> &CameraMove; pub fn knows(&self, rig: &str) -> bool; }   // unknown name → the entry called "default"
```

`data/cameras.toml` has `default` plus the four names in the prototype's sample: `low_angle_24mm` (rises: y 0.60→0.52, scale 1.10→1.18), `closeup_85mm` (scale 1.35→1.45, centred), `ots_50mm` (drifts: x 0.44→0.56, scale 1.20), `push_in_35mm` (scale 1.00→1.25), `default` (scale 1.04→1.10). All `InOut`.

Rules the tests pin: the picture always covers the whole frame (cover fit, then the view; a view that would show outside the picture is pulled back inside); a scene with no picture draws a dark slate; the frame at time `t` belongs to the scene `sequence.scene_at(t)` returns; `at` at or past the end is `OutOfRange`.

- [ ] **Step 1: Write the failing tests** (`tests/frames.rs`, with a helper `assert_matches_reference(name, &frame)`: exact size; at most 0.1% of pixels may differ by more than 2 per channel; `STUDIO_BLESS=1` rewrites the PNG)

```rust
#[test] fn push_in_starts_wide_and_ends_tight() { /* checker picture 1600×900; frames at 0 and at the last frame of scene 1; references push_in_first.png / push_in_last.png; also assert the centre pixel block is larger at the end */ }
#[test] fn a_portrait_picture_fills_a_landscape_frame_and_the_reverse() { /* no pixel equals the slate colour */ }
#[test] fn a_picture_with_odd_dimensions_renders() { /* 641×359 */ }
#[test] fn the_vertical_target_is_1080_by_1920_and_centred() {}
#[test] fn a_scene_without_a_picture_shows_the_slate() {}
#[test] fn the_same_inputs_give_the_same_bytes() { /* two calls, assert_eq!(a.rgba, b.rgba) */ }
#[test] fn an_unknown_camera_name_uses_the_default_move() {}
#[test] fn time_past_the_end_is_an_error_not_a_panic() {}
#[test] fn the_cache_stays_under_its_budget_and_reloads_what_it_dropped() { /* budget fits 2 pictures; ask for 3 in turn; bytes() ≤ budget; loader call count == 4 after asking for the first again */ }
#[test] fn frame_sizes_are_even() { assert_eq!(FrameSize::new(641, 359), FrameSize { width: 640, height: 358 }); }
```

- [ ] **Step 2: Run** `cargo test -p studio-render` — Expected: FAIL.
- [ ] **Step 3: Implement** with `tiny-skia` (`draw_pixmap`, bilinear). Scene progress = (frame start − scene start) / scene duration, eased. Bless the references once, look at each PNG, then commit them.
- [ ] **Step 4: Run** `cargo test -p studio-render` — Expected: PASS without `STUDIO_BLESS`.
- [ ] **Step 5:** `scripts/check.sh`; commit `studio-render: pictures, camera moves, picture cache`.

---

### Task 5: `studio-render` — captions and callouts

**Files:** Create `tools/fonts/fetch.sh`, `assets/fonts/…`, `data/captions.toml`, `crates/studio-render/src/{text,captions,callout}.rs`, `tests/text.rs`. Modify `cpu.rs`, `studio-data`.

**Interfaces — Produces:**

```rust
// studio-render
pub struct CaptionLine { pub words: Vec<WordCue>, pub start: Flicks, pub end: Flicks }
pub fn caption_lines(cues: &[WordCue], max_chars: usize) -> Vec<CaptionLine>;     // phrases; a single word longer than max_chars gets a line to itself
pub fn uncovered_characters(text: &str, fonts: &Fonts) -> Vec<char>;              // for validation and `studio status`
pub fn contrast_ratio(text_rgb: [u8; 3], behind_rgb: [u8; 3]) -> f32;             // WCAG relative-luminance formula
// studio-data
pub struct CaptionStyle { pub family: String, pub size: f32 /* fraction of frame height */, pub max_chars: usize, pub max_lines: usize,
    pub landscape: SafeZone, pub vertical: SafeZone, pub text: [u8; 3], pub highlight: [u8; 3], pub min_contrast: f32 /* 4.5 */ }
pub struct SafeZone { pub bottom: f32, pub side: f32, pub top: f32 }             // fractions of the frame
```

`data/captions.toml`: Inter, size 0.052, 32 characters, 2 lines; landscape safe zone bottom 0.08 side 0.05 top 0.05; vertical bottom 0.22 side 0.06 top 0.12; text white, highlight `#FBBF24`.

Rules: cues come from `RenderInputs.cues` for the scene, timed from the scene's start; the phrase shown is the line whose span holds the current time; the word being spoken is drawn in the highlight colour; when the measured contrast of the text against the picture behind it is under 4.5, a dark scrim is drawn behind the text block; the callout is a card inside the top safe zone that fades in over the scene's first 0.5 s; Devanagari is shaped with Noto Sans Devanagari by fallback; guides are drawn only when `Target.guides`.

- [ ] **Step 1 (owner's go-ahead, item 1):** write `tools/fonts/fetch.sh` (pinned release URLs and SHA-256, refuses a mismatch), run it, commit the font files with their `OFL.txt`.
- [ ] **Step 2: Write the failing tests** (`tests/text.rs`)

```rust
#[test] fn phrases_break_at_the_limit_and_keep_long_words_whole() { /* 9 words, max 20 chars → every line ≤ 20 chars except a 31-character single word alone on its line; spans are contiguous and ordered */ }
#[test] fn the_spoken_word_is_highlighted() { /* render at a time inside word 3; reference caption_word3.png; count of highlight-coloured pixels > 0 and differs from the frame inside word 1 */ }
#[test] fn captions_stay_inside_the_safe_zone_in_both_shapes() { /* find the bounding box of non-picture pixels by diffing against the same frame with empty cues; box lies within the zone for 1920×1080 and 1080×1920 */ }
#[test] fn a_scrim_appears_on_a_bright_picture_and_not_on_a_dark_one() { /* white picture → pixels behind text darker than the picture; black picture → unchanged */ }
#[test] fn contrast_formula_matches_known_values() { /* white on black 21.0; #777 on white ≈ 4.48 (below 4.5) */ }
#[test] fn devanagari_is_shaped_and_drawn() { /* "बॅटरी तंत्रज्ञान बदलत आहे": uncovered_characters is empty; reference caption_marathi.png */ }
#[test] fn emoji_and_unknown_characters_are_reported_not_drawn_as_boxes() { /* "fast 🔋 charge" → uncovered == ['🔋']; frame renders; the caption text drawn equals the text with the uncovered character removed */ }
#[test] fn empty_cues_and_empty_callout_draw_nothing() {}
#[test] fn the_callout_fades_in() { /* card pixel alpha effect at 0 s < at 0.25 s < at 0.6 s; equal after 0.5 s */ }
```

- [ ] **Step 3: Run** `cargo test -p studio-render` — Expected: FAIL.
- [ ] **Step 4: Implement** with `cosmic-text`, loading only the bundled fonts (no system font scan). Bless and inspect the references.
- [ ] **Step 5: Run** `cargo test -p studio-render` — Expected: PASS.
- [ ] **Step 6:** `scripts/check.sh`; commit `studio-render: captions, scrim, callout, bundled fonts`.

---

### Task 6: `studio-audio` — mix, ducking, loudness

**Files:** Create `crates/studio-audio/src/{lib,plan,mixer,duck,loudness}.rs`, `tests/mix.rs`, `data/audio.toml`. Modify `studio-data`.

**Interfaces — Produces:**

```rust
pub const RATE: u32 = 48_000;  pub const CHANNELS: usize = 2;
pub struct Placed { pub asset: AssetHash, pub start: Flicks, pub length: Flicks, pub source_in: Flicks, pub gain_millibel: i32, pub fade_in: Flicks, pub fade_out: Flicks }
pub struct MixPlan { pub voices: Vec<Placed>, pub music: Vec<Placed>, pub total: Flicks }
pub fn plan(project: &Project) -> MixPlan;        // a scene's voice starts at max(0, scene start − j_cut_lead); audio-track clips become music
pub trait AudioSource { fn open(&self, asset: &AssetHash) -> Result<Box<dyn Read + Send>, AudioError>; }   // 48 kHz stereo f32le
pub struct Mixer;  impl Mixer { pub fn new(plan: &MixPlan, levels: &AudioLevels, source: &dyn AudioSource) -> Result<Mixer, AudioError>;
                                pub fn read(&mut self, out: &mut [f32]) -> Result<usize, AudioError>; }     // frames written; 0 at the end; total frames == plan.total exactly
pub struct Loudness { pub integrated_lufs: f64, pub true_peak_dbtp: f64, pub range_lu: f64 }
pub struct Meter;  impl Meter { pub fn new() -> Meter; pub fn add(&mut self, frames: &[f32]); pub fn finish(self) -> Loudness; }
pub fn gain_db_for(measured: &Loudness, target_lufs: i8, ceiling_dbtp: f64) -> f64;
// studio-data
pub struct AudioLevels { pub duck_millibel: i32 /* -1200 */, pub attack: Flicks /* 150 ms */, pub release: Flicks /* 400 ms */, pub music_millibel: i32 /* -600 */, pub ceiling_dbtp: f64 /* -1.0 */ }
```

- [ ] **Step 1: Write the failing tests** (in-memory `AudioSource` of generated sine tones; no FFmpeg)

```rust
#[test] fn the_mix_is_exactly_as_long_as_the_project() { /* seed with media: frames == total.to_samples(48k) */ }
#[test] fn a_voice_plays_at_its_scene_start_and_a_j_cut_starts_it_early() {}
#[test] fn music_drops_under_a_voice_and_recovers_after() { /* music-only RMS in a window with voice ≈ 12 dB below a window without, ±1 dB; mid-attack value lies between */ }
#[test] fn gain_and_fades_are_applied() { /* -600 millibel halves amplitude ±1%; first sample of a fade-in is 0; last of a fade-out ≤ 1e-3 */ }
#[test] fn a_source_shorter_than_its_clip_ends_in_silence_not_an_error() {}
#[test] fn loudness_of_a_known_tone_is_measured() { /* 1 kHz stereo sine at -20 dBFS for 10 s → integrated -20.0 ± 0.3 LUFS (EBU Tech 3341 case); peak -20.0 ± 0.2 */ }
#[test] fn the_gain_reaches_the_target_unless_the_peak_ceiling_stops_it() { /* measured -20 LUFS, peak -6 → target -14 gives +5.0 (ceiling -1); peak -12 gives +6.0 */ }
#[test] fn silence_gets_no_gain() { /* integrated = -inf → 0.0 */ }
```

- [ ] **Step 2: Run** `cargo test -p studio-audio` — Expected: FAIL.
- [ ] **Step 3: Implement.** The mixer reads in blocks and holds at most one block per open source. Duck gain is a function of time computed from the voice clips' spans with linear ramps. `Meter` wraps the `ebur128` crate with true-peak mode.
- [ ] **Step 4: Run** `cargo test -p studio-audio` — Expected: PASS.
- [ ] **Step 5:** `scripts/check.sh`; commit `studio-audio: streamed mix, ducking, loudness`.

---

### Task 7: `studio-export` — MP4, captions files, checks

**Files:** Create `crates/studio-export/src/{lib,pump,encode,check,subtitles}.rs`, `tests/export.rs`.

**Interfaces — Consumes:** Tasks 3–6. **Produces:**

```rust
pub struct Cancel(Arc<AtomicBool>);   // new(), cancel(), is_cancelled(); Clone
pub struct ExportRequest<'a> { pub inputs: RenderInputs<'a>, pub compositor: &'a dyn Compositor, pub audio: &'a dyn AudioSource,
    pub levels: &'a AudioLevels, pub preset: &'a ExportPreset, pub target_lufs: i8, pub out_dir: &'a Path, pub base_name: &'a str,
    pub work_dir: &'a Path, pub cancel: &'a Cancel, pub progress: &'a (dyn Fn(u64, u64) + Sync) }      // frames done, frames total
pub struct Check { pub name: &'static str, pub passed: bool, pub detail: String }
pub struct ExportReport { pub video: PathBuf, pub srt: PathBuf, pub vtt: PathBuf, pub frames: u64, pub duration: Flicks,
    pub loudness: Loudness, pub checks: Vec<Check>, pub elapsed: Duration }        // Serialize
impl ExportReport { pub fn speed(&self) -> f64; pub fn passed(&self) -> bool; }
pub fn export(ffmpeg: &Ffmpeg, request: &ExportRequest<'_>) -> Result<ExportReport, ExportError>;
pub fn srt(lines: &[(Flicks, Flicks, String)]) -> String;   pub fn vtt(lines: &[(Flicks, Flicks, String)]) -> String;
pub enum ExportError { Cancelled, Blocked(Vec<Problem>), Render(RenderError), Audio(AudioError), Media(MediaError), Encoder(String), Io(std::io::Error) }
```

How it runs: validation with any `Blocking` problem → `Blocked`, nothing written. Pass 1 mixes to `work_dir/mix.f32` while metering. Pass 2 starts the encoder (`rawvideo` RGBA on stdin, the mix file as second input with a `volume` filter, `h264_videotoolbox` + `aac_at`, `+faststart`) writing `out_dir/<base>.<preset>.partial.mp4`; frames are rendered by `max(1, cores − 2)` threads into an ordered queue holding at most two frames per thread. Then the checks: frame count and duration within one frame; exactly one H.264 and one AAC stream; picture size equals the preset; loudness of the finished file's audio within 1.0 LU of target **or** peak at the ceiling. Only then the rename. Checks that fail keep the file under the final name but `passed()` is false. Any error or cancel removes the partial file and `mix.f32`.

- [ ] **Step 1: Write the failing tests** (`tests/export.rs`; pictures and tones made with `Ffmpeg::test_picture` / `test_tone`; a 3-scene, 6-second project at 640×360 to stay fast)

```rust
#[test] fn exports_a_playable_mp4_that_passes_its_own_checks() { /* probe: h264 640×360, aac, 6.0 s ± 1 frame; report.passed(); no *.partial.* and no mix.f32 left */ }
#[test] fn measured_loudness_is_near_the_target() { /* target -14 → |report.loudness.integrated_lufs + 14| ≤ 1.0 or peak ≥ -1.2 */ }
#[test] fn the_vertical_preset_gives_a_vertical_file() { /* scaled preset 360×640 */ }
#[test] fn cancelling_leaves_no_file() { /* cancel from the progress callback at frame 10 → Err(Cancelled); out_dir is empty */ }
#[test] fn an_encoder_that_dies_leaves_no_file() { /* Ffmpeg::at(dir with a script that exits 1 after reading 1 MB) → Err(Encoder); out_dir empty */ }
#[test] fn a_project_with_a_missing_picture_is_refused_before_any_work() { /* Blocked; the compositor was never called (counting wrapper) */ }
#[test] fn frames_reach_the_encoder_in_order() { /* a compositor that paints the frame number as a grey level; decode the MP4's frames 0, 50, 143 and compare levels ±6 */ }
#[test] fn memory_stays_bounded_while_the_encoder_is_slow() { /* counting compositor: frames produced − frames consumed never exceeds 2×threads + 2 */ }
#[test] fn srt_and_vtt_are_well_formed() {
    let lines = [(Flicks::from_millis(0), Flicks::from_millis(1500), "Hello there".to_string())];
    assert_eq!(srt(&lines), "1\n00:00:00,000 --> 00:00:01,500\nHello there\n");
    assert_eq!(vtt(&lines), "WEBVTT\n\n00:00:00.000 --> 00:00:01.500\nHello there\n");
}
```

- [ ] **Step 2: Run** `cargo test -p studio-export` — Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `cargo test -p studio-export` — Expected: PASS.
- [ ] **Step 5:** `scripts/check.sh`; commit `studio-export: MP4 with checks, caption files, cancel`.

---

### Task 8: `studio-providers` — capabilities, prices, stand-ins

**Files:** Create `crates/studio-providers/src/{lib,types,error,fake}.rs`, `tests/fake.rs`, `data/providers/gemini.toml`. Modify `studio-data`.

**Interfaces — Produces:**

```rust
pub struct Estimate { pub cost: Micros, pub seconds: u32 }
pub struct CallRecord { pub provider: String, pub model: String, pub cost: Micros, pub elapsed_ms: u64, pub prompt_version: String }
pub enum ProviderError { Network(String), RateLimited { retry_after: Option<Duration> }, ServerBusy(String), Rejected(String), BadRequest(String),
    Auth, BadResponse(String), HostNotAllowed(String), Unsupported(String) }
impl ProviderError { pub fn retryable(&self) -> bool; }     // Network, RateLimited, ServerBusy only

pub enum ImageSize { K1, K2, K4 }
pub struct ImageRequest { pub prompt: String, pub aspect: Aspect, pub size: ImageSize, pub prompt_version: String }       // all requests: Serialize
pub struct SpeechRequest { pub text: String, pub voice: String, pub language: Option<String>, pub prompt_version: String }
pub struct TranscribeRequest { pub audio: PathBuf, pub length: Flicks, pub language: Option<String> }
pub struct MusicRequest { pub prompt: String, pub prompt_version: String }
pub struct ResearchRequest { pub topic: String, pub thesis: String, pub prompt_version: String }
pub struct Source { pub title: String, pub url: String }
pub struct Claim { pub text: String, pub sources: Vec<Source> }                    // empty sources = unsourced
pub struct Research { pub summary: String, pub claims: Vec<Claim> }
pub struct TextRequest { pub prompt: String, pub schema: serde_json::Value, pub prompt_version: String }

#[async_trait] pub trait ImageGenerator: Send + Sync { fn estimate(&self, r: &ImageRequest) -> Estimate; async fn run(&self, r: &ImageRequest, out: &Path) -> Result<CallRecord, ProviderError>; }
#[async_trait] pub trait SpeechSynthesizer: Send + Sync { fn estimate(&self, r: &SpeechRequest) -> Estimate; async fn run(&self, r: &SpeechRequest, out: &Path) -> Result<CallRecord, ProviderError>; }
#[async_trait] pub trait Transcriber: Send + Sync { fn estimate(&self, r: &TranscribeRequest) -> Estimate; async fn run(&self, r: &TranscribeRequest) -> Result<(Vec<WordCue>, CallRecord), ProviderError>; }
#[async_trait] pub trait MusicGenerator: Send + Sync { fn estimate(&self, r: &MusicRequest) -> Estimate; async fn run(&self, r: &MusicRequest, out: &Path) -> Result<CallRecord, ProviderError>; }
#[async_trait] pub trait Researcher: Send + Sync { fn estimate(&self, r: &ResearchRequest) -> Estimate; async fn run(&self, r: &ResearchRequest) -> Result<(Research, CallRecord), ProviderError>; }
#[async_trait] pub trait TextGenerator: Send + Sync { fn estimate(&self, r: &TextRequest) -> Estimate; async fn run(&self, r: &TextRequest) -> Result<(serde_json::Value, CallRecord), ProviderError>; }
#[derive(Clone)] pub struct Providers { pub name: String, pub image: Arc<dyn ImageGenerator>, pub speech: Arc<dyn SpeechSynthesizer>,
    pub transcriber: Arc<dyn Transcriber>, pub music: Arc<dyn MusicGenerator>, pub researcher: Arc<dyn Researcher>, pub text: Arc<dyn TextGenerator> }
pub mod fake { pub fn providers(ffmpeg: &Ffmpeg) -> Providers;                          // estimates are zero
               pub fn priced(ffmpeg: &Ffmpeg, file: &ProviderFile) -> Providers;        // estimates and recorded costs from the price file; still no network
               pub struct Script; /* queue of errors to return before succeeding, per capability */
               pub fn scripted(ffmpeg: &Ffmpeg, script: Script) -> Providers; }
// studio-data
pub struct ProviderFile { pub name: String, pub host: String, pub read_on: String, pub image: ImageModel, pub speech: SpeechModel, pub transcribe: TranscribeModel, pub music: MusicModel, pub text: TextModel, pub grounding_per_request: Micros }
```

`data/providers/gemini.toml` (prices in micro-dollars, the higher post-change figures, read 2026-11-11): host `generativelanguage.googleapis.com`; image `gemini-nano-banana-2.1` 33 600 / 50 400 / 113 000 per image; speech `gemini-3.8-flash-lite-tts` 3 000 per 10 s, estimated at 2.6 words per second; transcribe `gemini-3.5-transcribe` 5 000 per minute, `max_timed_minutes = 30`; music `lyria-3.5` 80 000 per track; text `gemini-3.8-flash` 1 500 000 in / 7 500 000 out per million tokens; grounding 14 000 per request.

The stand-ins cost nothing and are deterministic: picture = a test card whose colour comes from the prompt's hash; speech = a tone lasting `words / 2.6` seconds (minimum 0.5 s), remembering text by output hash; transcriber = evenly spaced cues from that remembered text, `Unsupported` for audio it did not make; music = a 30 s tone; research = two claims, one sourced and one not; text = the smallest value that fits the schema's required fields.

- [ ] **Step 1: Write the failing tests**

```rust
#[tokio::test] async fn stand_ins_write_real_media_of_the_expected_length() { /* probe the outputs: Still; Audio ≈ words/2.6 s */ }
#[tokio::test] async fn the_stand_in_transcriber_returns_one_cue_per_word_inside_the_audio() {}
#[tokio::test] async fn a_scripted_stand_in_fails_as_told_then_succeeds() {}
#[test] fn only_transient_errors_are_retryable() { /* table over all variants */ }
#[test] fn estimates_follow_the_provider_file() { /* Gemini price maths without the network: K2 image → Micros(50_400); 26 words → 10 s → Micros(3_000); 61 s transcription → Micros(10_000) (whole minutes, rounded up) */ }
#[test] fn the_provider_file_rejects_a_negative_price_and_an_empty_model_name() {}
```

Price maths lives in `studio-providers::pricing` as plain functions over `ProviderFile`, so it is tested here and reused by Task 13.

- [ ] **Step 2: Run** `cargo test -p studio-providers` — Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** — Expected: PASS.
- [ ] **Step 5:** `scripts/check.sh`; commit `studio-providers: capabilities, price file, stand-ins`.

---

### Task 9: `studio-jobs` — durable, capped, repeatable

**Files:** Create `crates/studio-jobs/src/{lib,key,runner,retry,caps,ledger,events,log}.rs`, `tests/jobs.rs`.

**Interfaces — Consumes:** `JobRow`, `JobState`, `Estimate`, `CallRecord`, `ProviderError`, `Redactor`. **Produces:**

```rust
pub enum JobKind { Image, Speech, Transcribe, Music, Research, Storyboard, Export }     // as_str() snake_case
pub struct JobSpec { pub kind: JobKind, pub provider: String, pub model: String, pub prompt_version: String, pub request: serde_json::Value, pub estimate: Estimate }
pub fn idempotency_key(spec: &JobSpec) -> String;                                       // 64 hex; object keys sorted before hashing
pub struct Caps { pub project: Micros, pub day: Micros }      // Default: $2.00, $5.00
pub trait DayLedger: Send + Sync { fn spent_today(&self) -> Result<Micros, JobError>; fn add(&self, amount: Micros) -> Result<(), JobError>; }
pub struct FileLedger;   impl FileLedger { pub fn at(file: PathBuf) -> FileLedger; pub fn default_path() -> PathBuf; }   // <Application Support>/<BUNDLE_ID>/spend.json, keyed by UTC date, atomic write
pub struct MemoryLedger;
pub trait Pause: Send + Sync { fn wait(&self, d: Duration) -> BoxFuture<'_, ()>; }       // real: tokio sleep; tests: records and returns
pub struct Retry { pub attempts: u32 /*4*/, pub waits: [Duration; 3] /*1 s, 4 s, 16 s*/ }
pub enum JobEvent { Queued { id: String, kind: JobKind }, Started { id: String }, Retrying { id: String, attempt: u32, wait_ms: u64 },
    Reused { id: String }, Succeeded { id: String, cost: Micros }, NeedsApproval { id: String, estimate: Micros, committed: Micros, cap: Micros, which: &'static str },
    Failed { id: String, reason: String }, Cancelled { id: String } }                    // Serialize
pub struct Done { pub result: serde_json::Value, pub record: Option<CallRecord> }
pub struct Outcome { pub id: String, pub result: serde_json::Value, pub cost: Micros, pub reused: bool }
pub enum JobError { NeedsApproval { estimate: Micros, committed: Micros, cap: Micros, which: &'static str }, Failed(String), Cancelled, Store(StoreError), Ledger(String) }
pub struct Runner;
impl Runner {
    pub fn new(store: Arc<Mutex<ProjectStore>>, caps: Caps, ledger: Arc<dyn DayLedger>, pause: Arc<dyn Pause>, redactor: Redactor, per_provider: usize /*4*/) -> Runner;
    pub fn events(&self) -> tokio::sync::broadcast::Receiver<JobEvent>;
    pub fn approve_extra(&self, amount: Micros);                 // raises both caps for this Runner only
    pub fn cancel(&self);
    pub async fn run<F, Fut>(&self, spec: JobSpec, work: F) -> Result<Outcome, JobError>
        where F: Fn() -> Fut + Send + Sync, Fut: Future<Output = Result<Done, ProviderError>> + Send;
}
```

Order inside `run`: (1) a succeeded job with the same key → `Reused`, cost zero, no call; (2) project cap: `committed_spend + estimate > cap` → row saved as `WaitingForApproval`, `NeedsApproval`; (3) day cap likewise; (4) at most `per_provider` running at once; (5) call `work`; a retryable error waits (`retry_after` if given, capped at 60 s, else the table) and tries again up to 4 attempts; anything else fails at once; (6) on success the row gets the actual cost and the ledger is charged; (7) every transition is written to `logs/<job id>.jsonl` through the redactor.

- [ ] **Step 1: Write the failing tests** (`MemoryLedger`, a recording `Pause`, closures as work)

```rust
#[test] fn the_key_ignores_field_order_and_changes_with_the_model() {}
#[tokio::test] async fn a_finished_job_is_not_paid_for_twice() { /* same spec twice: work called once; second Outcome.reused, cost ZERO; ledger charged once */ }
#[tokio::test] async fn a_failed_job_is_tried_again_on_the_next_run() {}
#[tokio::test] async fn transient_errors_are_retried_with_the_stated_waits() { /* Network, RateLimited{retry_after: 7 s}, then Ok → waits recorded == [1 s, 7 s]; attempts == 3 */ }
#[tokio::test] async fn a_retry_after_of_an_hour_is_capped() { /* wait == 60 s */ }
#[tokio::test] async fn four_transient_errors_fail_the_job() { /* work called 4 times; Failed */ }
#[tokio::test] async fn a_refusal_is_not_retried() { /* Rejected → work called once */ }
#[tokio::test] async fn the_project_cap_stops_before_the_call() { /* cap $0.10, committed $0.08, estimate $0.05 → NeedsApproval{which:"project"}; work never called; row WaitingForApproval; after approve_extra($0.05) the same call succeeds */ }
#[tokio::test] async fn the_day_cap_holds_across_projects() { /* two stores, one ledger */ }
#[tokio::test] async fn no_more_than_the_limit_run_at_once() { /* 10 jobs, limit 4, a counter in work never exceeds 4 */ }
#[tokio::test] async fn cancel_stops_queued_work_and_marks_it() {}
#[tokio::test] async fn a_secret_in_an_error_never_reaches_the_log_or_the_row() { /* work fails with a message containing a registered secret → log file and JobRow.error contain "[redacted]" and not the secret */ }
#[test] fn the_ledger_file_survives_a_restart_and_forgets_yesterday() { /* FileLedger with an injected date */ }
```

- [ ] **Step 2: Run** `cargo test -p studio-jobs` — Expected: FAIL.
- [ ] **Step 3: Implement.** The store lock is held only while reading or writing a row, never across `work`.
- [ ] **Step 4: Run** — Expected: PASS.
- [ ] **Step 5:** `scripts/check.sh`; commit `studio-jobs: durable jobs with retries, caps and reuse`.

---

### Task 10: `studio-pipeline` — estimate, generate, render

**Files:** Create `crates/studio-pipeline/src/{lib,estimate,generate,render,prompts}.rs`, `tests/produce.rs`, `data/prompts/{image,music}.v1.txt`. Modify `studio-data`.

**Interfaces — Produces:**

```rust
pub struct Options { pub voice: String /*"Kore"*/, pub language: Option<String>, pub image_size: ImageSize /*K2*/, pub music: bool /*true*/, pub transcribe: bool /*true*/, pub pad: Flicks /*300 ms*/ }
pub struct RunnerParts { pub caps: Caps, pub ledger: Arc<dyn DayLedger>, pub pause: Arc<dyn Pause>, pub redactor: Redactor }
pub struct Engine;
impl Engine {
    pub fn open(project_dir: &Path, providers: Providers, ffmpeg: Ffmpeg, data: Data, runner_parts: RunnerParts) -> Result<Engine, PipelineError>;
    pub fn events(&self) -> broadcast::Receiver<JobEvent>;
    pub fn approve_extra(&self, amount: Micros);
    pub fn estimate(&self, options: &Options) -> Result<EstimateReport, PipelineError>;          // counts only work not already done
    pub async fn generate(&self, options: &Options) -> Result<GenerateReport, PipelineError>;
    pub async fn render(&self, presets: &[String], cancel: &Cancel) -> Result<Vec<ExportReport>, PipelineError>;
    pub fn status(&self) -> Result<Status, PipelineError>;
}
pub struct EstimateLine { pub kind: JobKind, pub count: u32, pub cost: Micros }
pub struct EstimateReport { pub lines: Vec<EstimateLine>, pub total: Micros, pub seconds: u32 }      // Serialize
pub struct GenerateReport { pub spent: Micros, pub reused: u32, pub made: u32, pub failed: Vec<(SceneId, String)>, pub caption_source: Vec<(SceneId, TranscriptSource)> }
pub struct Status { pub title: String, pub scenes: u32, pub duration: Flicks, pub problems: Vec<Problem>, pub spent: Micros, pub jobs: Vec<JobRow>, pub renders: Vec<PathBuf>, pub uncovered_characters: Vec<char> }
pub enum PipelineError { NeedsApproval { estimate: Micros, committed: Micros, cap: Micros, which: &'static str }, Blocked(Vec<Problem>), Store(StoreError), Job(String), Export(ExportError), Media(MediaError), Data(String) }
```

`generate`, per scene and concurrently: picture job → a file in `cache/incoming/<job id>` → **probe it** (must be `Still`) → `import_asset(Generated{..})` → `SetScenePicture`. Speech job (skipped for empty narration) → probe (must be `Audio`) → import → `SetSceneVoice` → `SetSceneDuration` to `voice length + pad`, rounded up to a whole frame, clamped to the allowed range; a scene with no narration keeps `target_duration`. Transcribe job → `put_transcript(.., Transcribed)`; on `Unsupported` or failure → `put_transcript(estimate_word_cues(..), Estimated)` and the run continues. Then one music job → import → an audio track named `music` (`AddTrack` if absent, old music clips removed) with clips laid end to end to cover the total, the last trimmed, 2 s fade at each end. All project changes go through `store.apply` with the current revision. A scene whose job fails is listed in `failed`; the others finish.

`data/prompts/image.v1.txt` has the placeholders `{thesis}` `{title}` `{narration}` `{style}` `{camera}` and ends by asking for no text or lettering in the picture. Filling is plain substitution; a placeholder left unfilled is an error at load time.

- [ ] **Step 1: Write the failing tests** (`tests/produce.rs`; stand-in providers, `fake::priced` where money matters; the prototype's 4-scene spec; the two draft presets)

```rust
#[tokio::test] async fn a_spec_becomes_a_project_with_pictures_voices_music_and_fitted_scenes() {
    /* after generate: every scene has picture and voice; duration == round-up-to-frame(voice + 300 ms); one audio track whose clips cover total with no gap; validate() has no Blocking problem; script digest unchanged; every change is undoable (undo N times returns to the opening state) */ }
#[tokio::test] async fn the_estimate_matches_what_is_then_spent_and_drops_to_zero_afterwards() { /* fake::priced: estimate.total == report.spent; a second estimate is ZERO */ }
#[tokio::test] async fn running_twice_makes_nothing_new() { /* second GenerateReport: made 0, reused == first.made, spent ZERO; revision unchanged */ }
#[tokio::test] async fn changing_one_narration_remakes_only_that_scene() { /* SetNarration on scene 2, generate again: made == 3 (its picture, because the picture prompt contains the narration; its voice; its transcript); the other scenes and the music are reused; the music clips are re-laid to the new total */ }
#[tokio::test] async fn a_provider_that_returns_a_web_page_instead_of_a_picture_fails_that_scene_only() { /* scripted stand-in writes "<html>" → failed == [scene_02]; no asset imported for it; other scenes complete */ }
#[tokio::test] async fn a_scene_with_no_narration_keeps_its_target_length_and_gets_no_voice() {}
#[tokio::test] async fn a_voice_longer_than_the_maximum_scene_is_clamped_and_reported() {}
#[tokio::test] async fn when_transcription_is_unavailable_captions_fall_back_to_the_estimate() { /* caption_source all Estimated; render still works */ }
#[tokio::test] async fn crossing_the_cap_stops_before_anything_is_spent() { /* cap $0.01 → NeedsApproval; jobs table has no Succeeded row */ }
#[tokio::test] async fn render_writes_both_shapes_with_caption_files_and_passing_checks() { /* two reports, each passed(); files exist in renders/; srt has one entry per caption line */ }
#[tokio::test] async fn render_refuses_a_project_with_a_missing_picture() { /* Blocked */ }
```

- [ ] **Step 2: Run** `cargo test -p studio-pipeline` — Expected: FAIL.
- [ ] **Step 3: Implement.** `render` runs each export inside `spawn_blocking`, one preset after the other, sharing one `PictureCache` (512 MB budget, loader = `decode_still` capped at the larger preset edge × 1.5).
- [ ] **Step 4: Run** — Expected: PASS.
- [ ] **Step 5:** `scripts/check.sh`; commit `studio-pipeline: estimate, generate, render with stand-ins`.

---

### Task 11: `studio-cli` — the one command

**Files:** Create `crates/studio-cli/src/{main,args,output}.rs`, `src/commands/{new,status,estimate,generate,render,run,doctor}.rs`, `tests/e2e.rs`. The binary is named `studio` in this crate's `Cargo.toml`; the user-facing name still comes from `studio_brand` in help text.

**Interfaces — Produces (the command line):**

```
studio new <project-dir> --spec <file>
studio status <project-dir>
studio estimate <project-dir>
studio generate <project-dir> [--stand-in[=priced]] [--approve <dollars>] [--voice <name>] [--no-music] [--image-size 1k|2k|4k]
studio render <project-dir> [--preset <name>]...          default: landscape-1080 and vertical-1080
studio run <project-dir | spec-file> [same options as generate and render]
studio doctor
global: --json     (machine output on stdout; progress and logs on stderr)
exit codes: 0 done · 1 failed · 2 bad usage · 3 needs approval to spend · 4 blocked by validation · 130 interrupted
```

`run` on a spec file creates `<spec name>.<PROJECT_EXTENSION>` beside it, or opens it if it exists. Before any paid step it prints the estimate; without `--approve` it stops with exit 3 whenever the estimate is above zero, saying exactly which command to run. Ctrl-C cancels the runner and the export and exits 130. `doctor` reports: helper found and its licence, bundled fonts load, data files valid, key present (yes or no, never the value).

- [ ] **Step 1: Write the failing tests** (`tests/e2e.rs`, `assert_cmd`, always `--stand-in`, `STUDIO_FFMPEG_DIR` set, `--preset draft-360 --preset draft-360-vertical`)

```rust
#[test] fn one_command_turns_a_spec_into_two_videos() {
    /* studio run fixture.spec.md --stand-in --json → exit 0; stdout is one JSON object with "renders": [2 items], each "passed": true;
       ffprobe each file: h264 + aac, duration within one frame of the JSON's; sizes 640×360 and 360×640; .srt and .vtt beside them */ }
#[test] fn running_it_again_reuses_everything() { /* second run: "made": 0 */ }
#[test] fn without_approval_a_paid_run_stops_with_code_3_and_spends_nothing() { /* --stand-in=priced, no --approve → code 3; stderr names the amount and `--approve`; status --json shows spent 0 */ }
#[test] fn a_broken_spec_is_code_2_with_the_line_at_fault() {}
#[test] fn status_lists_scenes_problems_spend_and_renders() {}
#[test] fn an_interrupt_during_render_leaves_no_partial_file() { /* spawn, wait for the first progress line on stderr, send SIGINT (via `kill -INT <pid>`), expect code 130, renders/ has no *.partial.* */ }
#[test] fn doctor_never_prints_a_key() { /* MemoryStore is not reachable from the binary; assert the output contains "key: present" or "key: not set" and matches no Redactor pattern */ }
#[test] fn json_mode_puts_nothing_but_json_on_stdout() {}
```

- [ ] **Step 2: Run** `cargo test -p studio-cli` — Expected: FAIL.
- [ ] **Step 3: Implement** with `clap` derive. With `--stand-in` the engine uses `fake::providers`, with `--stand-in=priced` `fake::priced` (a dry run that shows real prices and makes no calls); without it, this task returns "no provider configured yet" (exit 1) — Gemini arrives in Task 13.
- [ ] **Step 4: Run** — Expected: PASS.
- [ ] **Step 5:** Make the first watchable file: `cargo run -p studio-cli -- run crates/studio-spec/tests/fixtures/prototype.video.spec.md --stand-in` into the scratchpad, open the landscape MP4, and confirm by eye: camera moves, captions inside the frame, tone under the pictures. Record what was seen in the ledger.
- [ ] **Step 6:** `scripts/check.sh`; commit `studio-cli: new, status, estimate, generate, render, run, doctor`.

---

### Task 12: Gemini, as documented today

No code. The design's assumption "Gemini's current models and prices match" is checked here against the official pages, before a client is written.

**Files:** Create `docs/provider-notes/gemini.md`, `crates/studio-providers/tests/fixtures/gemini/{image,speech,transcribe,music,text_json,research,models,error_429,error_400,error_refused}.json`.

- [ ] **Step 1:** In the built-in browser read the official pages for: model list, pricing, image generation, speech generation, transcription, music generation, structured output, grounding with search, rate limits and errors (starting points: sources 1, 2, 15, 16 in the research file).
- [ ] **Step 2:** For each of the six calls write into the notes: endpoint and method, the auth header, every request field the client will send, the response fields it will read (where the media bytes or link are, where usage and cost inputs are), the size and length limits, how a refusal is reported, how "slow down" is reported and whether it carries a wait time. Date each fact.
- [ ] **Step 3:** Save one request and one response example per call as fixtures, copied from the documentation's own examples with media payloads cut to a few bytes. Add the three error bodies.
- [ ] **Step 4:** Compare with `data/providers/gemini.toml` and the research file. Correct the file where the pages differ; record each correction in the decision log.
- [ ] **Step 5:** Verification: every fixture parses as JSON (`for f in …; do python3 -m json.tool "$f" >/dev/null; done` → no output), and the notes have a section for each of the six calls plus errors. Commit `Gemini provider notes and fixtures`.

If a page shows that a capability is no longer offered through this API (as happened to two model families this year), stop that capability at the stand-in, say so in the notes and the exit check, and continue: the pipeline already tolerates a missing transcriber, and a missing music model means `--no-music`.

---

### Task 13: Gemini client

**Files:** Create `crates/studio-providers/src/gemini/{mod,http,image,speech,transcribe,music,models}.rs`, `tests/gemini.rs`, `crates/studio-cli/src/commands/key.rs`. Modify `doctor.rs`, `generate.rs`, `run.rs`.

**Interfaces — Consumes:** Task 12's notes and fixtures; `pricing`; `SecretStore`. **Produces:**

```rust
pub struct Gemini;
impl Gemini {
    pub fn new(file: ProviderFile, key: Secret, base_url: Option<Url> /* tests only */) -> Result<Gemini, ProviderError>;
    pub fn providers(self) -> Providers;                                  // researcher and text filled in Task 14; until then they return Unsupported
    pub async fn missing_models(&self) -> Result<Vec<String>, ProviderError>;   // configured names absent from the provider's list
}
pub const KEY_NAME: &str = "gemini_api_key";
```

```
studio key set gemini        hidden prompt on the terminal; refuses to read from a pipe
studio key test gemini       lists models (free); prints which configured names are missing
studio key delete gemini
```

- [ ] **Step 1: Write the failing tests** (`tests/gemini.rs`; `wiremock` on 127.0.0.1 serving Task 12's fixtures; key `Secret::new("test-key-not-real")`)

```rust
#[tokio::test] async fn an_image_call_sends_the_documented_request_and_writes_the_picture() { /* request body equals fixture request (key order ignored); auth header present; out file holds the decoded bytes; CallRecord.cost == Micros(50_400) for K2 */ }
#[tokio::test] async fn speech_writes_a_wav_the_helper_can_probe() {}
#[tokio::test] async fn transcription_maps_word_offsets_to_cues() { /* fixture's offsets → Flicks exactly */ }
#[tokio::test] async fn music_writes_the_track() {}
#[tokio::test] async fn slow_down_carries_the_wait_time() { /* error_429 → RateLimited{retry_after: Some(..)} as the notes say */ }
#[tokio::test] async fn a_refusal_is_rejected_not_retried() { /* error_refused → Rejected, retryable()==false */ }
#[tokio::test] async fn a_bad_key_is_auth_and_the_key_is_not_in_the_error() {}
#[tokio::test] async fn a_web_page_or_an_empty_body_is_a_bad_response() {}
#[tokio::test] async fn a_redirect_is_not_followed() { /* 302 to another host → BadResponse; the other host receives nothing */ }
#[tokio::test] async fn a_host_outside_the_provider_file_is_refused() { /* a link in a response pointing elsewhere → HostNotAllowed */ }
#[tokio::test] async fn missing_models_are_named() { /* models.json lacks the music model → ["lyria-3.5"] */ }
#[tokio::test] async fn audio_over_thirty_minutes_is_refused_without_a_call() {}
#[test] fn the_key_never_appears_in_debug_output_of_the_client() {}
// crates/studio-cli/tests/e2e.rs
#[test] fn key_set_refuses_piped_input() { /* echo x | studio key set gemini → code 2, nothing stored */ }
#[tokio::test] #[ignore] async fn live_smoke() { /* needs STUDIO_LIVE=1 and the key: model list; one K1 image; one 5-word speech; transcribe it; total estimate printed first, ≤ $0.15 */ }
```

- [ ] **Step 2: Run** `cargo test -p studio-providers` — Expected: FAIL.
- [ ] **Step 3: Implement.** One `http` module owns the `reqwest` client (rustls, redirects off, 120 s timeout, host allow-list, key sent only as the documented header) and maps status and body to `ProviderError`. If `cargo deny` rejects a licence the TLS stack brings in, add only that licence to `deny.toml` if it is a permissive one and record it; otherwise change the crypto provider.
- [ ] **Step 4: Run** — Expected: PASS (live test ignored).
- [ ] **Step 5 (owner, item 2):** ask the owner to run `studio key set gemini`, then run `studio key test gemini` and the live smoke test. Record the actual cost and any difference from the notes. If the owner prefers to wait, mark this step open in the ledger and continue with Task 14's offline work.
- [ ] **Step 6:** `scripts/check.sh`; commit `studio-providers: Gemini image, speech, transcription, music`.

---

### Task 14: Research and storyboard

**Files:** Create `crates/studio-providers/src/gemini/text.rs`, `crates/studio-pipeline/src/research.rs`, `crates/studio-cli/src/commands/research.rs`, `data/prompts/{research,storyboard}.v1.txt`.

**Interfaces — Produces:**

```rust
impl Engine { pub async fn research(&self, scenes_wanted: u32, seconds_wanted: u32) -> Result<ResearchReport, PipelineError>; }
pub struct ResearchReport { pub claims: u32, pub unsourced: u32, pub scenes_written: u32, pub spent: Micros }
```

```
studio new <project-dir> --title <t> --topic <t> --thesis <t>
studio research <project-dir> [--scenes 12] [--seconds 80] [--approve <dollars>] [--stand-in]
```

Research reads the brief, stores claims with their sources in the database (`put_research_json`, Task 2), asks the text model for a storyboard as JSON against a schema (scene title, narration, camera name from the camera table, style, optional callout, target seconds), validates it, and applies it as one `ReplaceScript` command, which also rewrites the spec file. The script digest is taken after that write (design 7.2a).

- [ ] **Step 1: Write the failing tests**

```rust
#[tokio::test] async fn research_fills_the_spec_with_scenes_and_keeps_sources() { /* stand-ins: spec file now has the scenes; research() returns claims; unsourced == 1; one undo restores the empty script */ }
#[tokio::test] async fn a_storyboard_that_does_not_fit_the_schema_is_rejected_and_nothing_changes() { /* scripted text stand-in returns {"scenes": "lots"} → Job error; revision unchanged */ }
#[tokio::test] async fn a_camera_name_the_table_does_not_know_becomes_the_default_with_a_warning() {}
#[tokio::test] async fn model_text_is_never_used_as_a_path_or_markup() { /* a scene title "../../etc/passwd <script>" ends up only as text in the spec; no file outside the project is created */ }
#[tokio::test] async fn research_does_not_reopen_itself() { /* brief digest unchanged; second research() reuses both jobs */ }
#[tokio::test] async fn grounded_and_structured_calls_send_the_documented_requests() { /* wiremock with Task 12 fixtures; sources parsed from the grounding fields */ }
```

- [ ] **Step 2: Run** `cargo test -p studio-providers -p studio-pipeline` — Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** — Expected: PASS.
- [ ] **Step 5:** `scripts/check.sh`; commit `Research and storyboard through the pipeline`.

---

### Task 15: Ten minutes, measured

**Files:** Create `samples/ten-minutes.video.spec.md` (100 scenes of about 6 s, generated by a small script kept in `tools/samples/`), `scripts/measure-long.sh`, `docs/phases/phase-1-measurements.md`.

- [ ] **Step 1:** Write `scripts/measure-long.sh`: build `studio` in release mode; run `/usr/bin/time -l studio run samples/ten-minutes.video.spec.md --stand-in --json` into the scratchpad; read "maximum resident set size" and the report's `elapsed` and `duration`; sample the FFmpeg child's memory once a second with `ps`; print one line per measure and exit non-zero if a target is missed.
- [ ] **Step 2:** Run it. Expected, from design 8.1 and 8.6: peak memory of `studio` plus its helper **under 1.5 GB**; each 1080p export **faster than real time** (speed > 1.0); both reports `passed`.
- [ ] **Step 3:** If a target is missed, find the cause with measurement (which stage, how many pictures held, queue depth) before changing anything; fix; add a test that would have caught it; run again.
- [ ] **Step 4:** Write the numbers, the machine, and the date into `docs/phases/phase-1-measurements.md`. Commit `Ten-minute stand-in run measured`.

---

### Task 16: A real video, and the exit check

**Files:** Create `samples/batteries-80s.video.spec.md`, `docs/phases/phase-1-exit.md`. Modify `docs/decisions/decision-log.md`.

- [ ] **Step 1:** Write the 80-second sample: the prototype's topic and thesis, 12 scenes, narration sized by the reading-rate rule so `validate` raises no warning.
- [ ] **Step 2:** `studio estimate` on it. Expected: about $0.75 (12 pictures at 2K $0.60, voice about $0.03, transcription about $0.02, music $0.08). Show the owner the figure.
- [ ] **Step 3 (owner, item 2):** with the owner's yes, `studio run samples/batteries-80s.video.spec.md --approve 1.00`. Expected: exit 0; two MP4s between 60 and 90 s; both reports `passed`; spend within 10% of the estimate.
- [ ] **Step 4:** Check the files independently of the engine's own report: `ffprobe` each (1920×1080 and 1080×1920, H.264 + AAC), and measure loudness of each with the `Meter` through a small test binary. Run it a second time and confirm it spends nothing.
- [ ] **Step 5:** Send both videos to the owner. The question the design asks at this point is theirs: is this good enough to publish? Record their answer and what they would change.
- [ ] **Step 6:** Write `docs/phases/phase-1-exit.md` in the form of the phase 0 exit check: each exit criterion with its proof, what exists, Review Focus coverage, total spent, not verified, limitations carried forward. Final review is a self-review (D-097); say so.
- [ ] **Step 7:** `scripts/check.sh` from `cargo clean`; commit `Phase 1 exit check`.

---

## What this plan leaves out on purpose

| Left out | Where it goes |
|---|---|
| Generated video clips, imported footage, more than one picture per scene | Phase 3 |
| Colour looks, motion graphics, transitions, animated caption styles | Phase 3 |
| Per-scene focus point for the vertical crop | Phase 2 or 3, with a screen to set it |
| Approval gates, schedule, series | Phase 5 |
| Content-credentials manifest, interchange files, audio-description track | Phase 6 (manifest), phase 3 (interchange) |
| A second AI route | Phase 3 |
| Transcribing audio longer than 30 minutes | Phase 4 |
| `studio publish` | Phase 6 |

## Self-review

- **Spec coverage.** 7.3 → Task 3. 7.4 → Tasks 4, 5. 7.5 → Task 6. 7.6 → Tasks 8, 12, 13, 14. 7.7 → Tasks 2, 9. 7.9 (MP4, presets, caption files, post-export check) → Task 7. 7.11 command line → Tasks 11, 13, 14. 8.1 memory → Tasks 4, 7, 15. 8.2 → constraints, Tasks 3, 9, 13, 14. 8.5 → Tasks 7, 9, 11. 8.6 export speed → Task 15. 8.7 per-job logs → Task 9. Exit criteria → Tasks 15, 16.
- **Known gap against the design, stated rather than hidden:** design 7.7 says running jobs "are resumed or retried" on restart. Here an interrupted job is put back in the queue and re-done when the same command is run again; finished work is reused. A call that the provider completed in the instant before a crash, but that was not yet recorded, would be paid for twice. The window is the few milliseconds between the response and the database write.
- **Types.** `Micros`, `JobRow`, `Picture`, `Frame`, `ExportPreset`, `Providers`, `JobSpec`, `Options` are each defined once (Tasks 1, 2, 3, 4, 3, 8, 9, 10) and used under the same names later.
