//! The desktop app. Built only with `--features window`.
//!
//! The window holds no state of its own: it asks for one frame at a time, as raw pixels over a
//! custom protocol, and the frame is drawn off the interface's thread by the same function the
//! export uses. Every sentence comes from `data/ui/en.toml` and the look from `data/ui/theme.css`.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use dioxus::desktop::wry::http::Response;
use dioxus::desktop::{Config, WindowBuilder, use_asset_handler};
use dioxus::prelude::*;
use topslate_api::{Api, GenKind, GenModel, KeyProvider, KeyState, MakeAnswer, MakeAsk};
use topslate_app::timeline::{RowKind, Timeline};
use topslate_app::{ProjectSource, ScriptOnDisk, SourceError};
use topslate_core::testing::seed_project_with_media;
use topslate_core::{AssetHash, Flicks, Micros, SceneId, WordCue};
use topslate_export::FileAudio;
use topslate_media::Ffmpeg;
use topslate_media::Picture;
use topslate_render::{CpuCompositor, NoFootage, PictureSource, RenderError};

mod export_panel;
use export_panel::ExportPanel;

const STRINGS: &str = include_str!("../../../data/ui/en.toml");
const THEME: &str = include_str!("../../../data/ui/theme.css");
const PAGE: &str = include_str!("page.js");
const CHECK: &str = include_str!("check.js");

/// How long measure mode plays for.
const MEASURE_SECONDS: u64 = 10;

/// `--measure-timeline=200`: how many clips the made-up project of the timeline measurement has.
fn timeline_clips() -> Option<usize> {
    std::env::args().find_map(|a| {
        a.strip_prefix("--measure-timeline=")
            .and_then(|n| n.parse().ok())
    })
}

/// A made-up project of `n` scenes, for measuring the timeline (E16a): each scene two seconds with a
/// voice block, one music block across them all, one flat picture for every scene, and a second of
/// silence for its sound (the measurement does not play it).
fn timeline_source(n: usize) -> ProjectSource {
    use topslate_core::testing::fake_hash;
    use topslate_core::{Clip, ClipId, Track, TrackId, TrackKind};
    let template = seed_project_with_media();
    let picture = fake_hash(1);
    let mut project = template.clone();
    let scene = template.sequence.scenes[0].clone();
    project.sequence.scenes = (0..n)
        .map(|i| {
            let mut s = scene.clone();
            s.id = SceneId::new(format!("scene_{i:04}"));
            s.title = format!("Scene {}", i + 1);
            s.duration = Flicks::from_millis(2_000);
            s.target_duration = s.duration;
            s.picture = Some(picture.clone());
            s.voice = Some(fake_hash(2));
            s
        })
        .collect();
    let total = project.sequence.total_duration();
    project.sequence.tracks = vec![Track {
        id: TrackId::new("music"),
        kind: TrackKind::Audio,
        clips: vec![Clip {
            id: ClipId::new("music-1"),
            asset: fake_hash(3),
            start: Flicks::ZERO,
            duration: total,
            source_in: Flicks::ZERO,
            gain_millibel: 0,
            fade_in: Flicks::ZERO,
            fade_out: Flicks::ZERO,
        }],
    }];
    let data = topslate_data::load().expect("the bundled data loads");
    let ffmpeg = Ffmpeg::locate().expect("the media helper is found");
    // A second of silence: a project of one silent scene.
    let mut quiet = template.clone();
    quiet.sequence.scenes.truncate(1);
    quiet.sequence.scenes[0].voice = None;
    quiet.sequence.scenes[0].duration = Flicks::from_millis(1_200);
    quiet.sequence.tracks.clear();
    let mix = topslate_app::sound::mix_wav(&quiet, &data.audio, &FileAudio::new(ffmpeg, |_| None))
        .expect("a second of silence");
    let mut pictures = HashMap::new();
    pictures.insert(
        picture,
        Arc::new(Picture {
            width: 1920,
            height: 1080,
            rgba: [70, 90, 150, 255].repeat(1920 * 1080),
        }),
    );
    // Five words heard in each scene's voice, so the captions row is measured too.
    let cues: BTreeMap<SceneId, Vec<WordCue>> = project
        .sequence
        .scenes
        .iter()
        .map(|s| {
            let words = ["the", "words", "heard", "in", "it"]
                .iter()
                .enumerate()
                .map(|(k, w)| WordCue {
                    word: (*w).to_string(),
                    start: Flicks::from_millis(k as i64 * 400),
                    end: Flicks::from_millis(k as i64 * 400 + 350),
                })
                .collect();
            (s.id.clone(), words)
        })
        .collect();
    ProjectSource::from_parts(
        format!("{n} clips"),
        project,
        cues,
        Box::new(Pictures(pictures)),
        Box::new(NoFootage),
        CpuCompositor::new(&data).expect("the compositor starts"),
        mix,
    )
}

/// `--measure=60` plays for 60 seconds (to see the sound drift); `--measure` plays for 10.
fn measure_seconds() -> u64 {
    std::env::args()
        .find_map(|a| a.strip_prefix("--measure=").and_then(|n| n.parse().ok()))
        .unwrap_or(MEASURE_SECONDS)
}

/// A sentence by key, or `None` when there is none (so a caller can fall back).
fn try_text(group: &str, key: &str) -> Option<String> {
    static TABLE: std::sync::OnceLock<toml::Table> = std::sync::OnceLock::new();
    let table = TABLE.get_or_init(|| STRINGS.parse().unwrap_or_default());
    table
        .get(group)
        .and_then(|g| g.get(key))
        .and_then(toml::Value::as_str)
        .map(str::to_string)
}

fn text(group: &str, key: &str) -> String {
    static TABLE: std::sync::OnceLock<toml::Table> = std::sync::OnceLock::new();
    let table = TABLE.get_or_init(|| STRINGS.parse().unwrap_or_default());
    table
        .get(group)
        .and_then(|g| g.get(key))
        .and_then(toml::Value::as_str)
        // A missing key shows as itself, so a gap is seen and never blank.
        .map_or_else(|| format!("{group}.{key}"), str::to_string)
}

struct Pictures(HashMap<AssetHash, Arc<Picture>>);

impl PictureSource for Pictures {
    fn picture(&self, asset: &AssetHash) -> Result<Arc<Picture>, RenderError> {
        self.0
            .get(asset)
            .cloned()
            .ok_or_else(|| RenderError::PictureUnavailable(asset.clone(), "missing".into()))
    }
}

/// The built-in sample: the seed project with a flat picture for each scene and a tone for each voice.
/// Only the measurements and the screen audit use it; a person opens a real project.
fn demo_source() -> ProjectSource {
    let project = seed_project_with_media();
    let mut pictures = HashMap::new();
    for (i, scene) in project.sequence.scenes.iter().enumerate() {
        if let Some(hash) = &scene.picture {
            pictures.insert(
                hash.clone(),
                Arc::new(Picture {
                    width: 1920,
                    height: 1080,
                    rgba: [60 + 40 * i as u8, 90, 160, 255].repeat(1920 * 1080),
                }),
            );
        }
    }
    let data = topslate_data::load().expect("the bundled data loads");
    let ffmpeg = Ffmpeg::locate().expect("the media helper is found");
    let folder = std::env::temp_dir().join(format!("topslate-app-demo-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a temporary folder");
    let mut tones = HashMap::new();
    for (i, scene) in project.sequence.scenes.iter().enumerate() {
        if let Some(voice) = &scene.voice {
            let file = folder.join(format!("voice{i}.wav"));
            ffmpeg
                .test_tone(&file, scene.duration, 300 + 100 * i as u32)
                .expect("a tone");
            tones.insert(voice.clone(), file);
        }
    }
    let audio = FileAudio::new(ffmpeg, move |h| tones.get(h).cloned());
    let mix = topslate_app::sound::mix_wav(&project, &data.audio, &audio).expect("the mix");
    let _ = std::fs::remove_dir_all(&folder);
    ProjectSource::from_parts(
        text("studio", "sample"),
        project,
        BTreeMap::<SceneId, Vec<WordCue>>::new(),
        Box::new(Pictures(pictures)),
        Box::new(NoFootage),
        CpuCompositor::new(&data).expect("the compositor starts"),
        mix,
    )
}

/// What the Studio is showing: the project, where it lives (a sample has no folder), and a number
/// that changes with every project opened so the page starts afresh.
#[derive(Clone)]
struct Opened {
    source: Arc<ProjectSource>,
    dir: Option<PathBuf>,
    version: u32,
    /// What the program says is wrong with the project, as it was when it was opened.
    problems: Vec<topslate_api::Problem>,
    /// Where the playhead starts (kept across an edit).
    at_frame: u64,
    /// Whether an edit can be taken back or made again.
    can: topslate_api::EditDone,
    /// What to say first (after an edit: what was done).
    note: String,
}

impl PartialEq for Opened {
    fn eq(&self, other: &Opened) -> bool {
        self.version == other.version && self.dir == other.dir
    }
}

/// The project the frame and sound handlers read from. They run off the interface's threads, so it
/// is shared, not a signal.
#[derive(Clone)]
struct Shared(Arc<std::sync::RwLock<Option<Arc<ProjectSource>>>>);

impl Shared {
    fn current(&self) -> Option<Arc<ProjectSource>> {
        self.0.read().ok().and_then(|held| held.clone())
    }
}

/// How a screen opens a project in the Studio.
#[derive(Clone)]
struct Opener {
    slot: Signal<Option<Opened>>,
    shared: Shared,
    nav: Signal<Screen>,
    api: Arc<Api>,
}

impl Opener {
    fn show(&self, source: Arc<ProjectSource>, dir: Option<PathBuf>, ready: Ready) {
        let mut slot = self.slot;
        let version = slot.read().as_ref().map_or(1, |o| o.version + 1);
        if let Ok(mut held) = self.shared.0.write() {
            *held = Some(source.clone());
        }
        slot.set(Some(Opened {
            source,
            dir,
            version,
            problems: ready.problems,
            at_frame: ready.at_frame,
            can: ready.can,
            note: ready.note,
        }));
    }

    /// Opens the project in `dir` off the interface's thread; `say` is told what is happening and,
    /// if it cannot be opened, why, in the person's words.
    fn open(&self, dir: PathBuf, mut say: impl FnMut(String) + 'static) {
        say(text("home", "opening"));
        let me = self.clone();
        let api = self.api.clone();
        spawn(async move {
            let there = dir.clone();
            let result = away(move || read_project(&api, &there, 0, String::new())).await;
            match result {
                Some(Ok((source, ready))) => {
                    say(String::new());
                    me.show(Arc::new(source), Some(dir), ready);
                    let mut nav = me.nav;
                    nav.set(Screen::Studio);
                }
                Some(Err(why)) => say(why),
                None => say(text("first_run", "checks_failed")),
            }
        });
    }
}

/// What the Studio needs beside the frames, read when a project is opened.
struct Ready {
    problems: Vec<topslate_api::Problem>,
    at_frame: u64,
    can: topslate_api::EditDone,
    note: String,
}

/// Reads a project for the Studio (off the window's thread): its frames and sound, what the
/// program says is wrong with it, and whether an edit can be taken back.
fn read_project(
    api: &Api,
    dir: &Path,
    at_frame: u64,
    note: String,
) -> Result<(ProjectSource, Ready), String> {
    let ffmpeg = Ffmpeg::locate()
        .map_err(|e| text("studio", "could_not_open").replace("{why}", &e.to_string()))?;
    let source = ProjectSource::open(dir, ffmpeg).map_err(|e| source_said(&e))?;
    // What the program says is wrong, shown beside what it is wrong with.
    let problems = api.project(dir).map(|v| v.problems).unwrap_or_default();
    let can = api.edit_state(dir).unwrap_or(topslate_api::EditDone {
        can_undo: false,
        can_redo: false,
    });
    Ok((
        source,
        Ready {
            problems,
            at_frame,
            can,
            note,
        },
    ))
}

/// The edits the Studio's buttons and keys make, on the selected scene.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum EditKind {
    Split,
    Shorter,
    Longer,
    Earlier,
    Later,
    Delete,
    Undo,
    Redo,
}

impl EditKind {
    fn from_key(word: &str) -> Option<EditKind> {
        Some(match word {
            "split" => EditKind::Split,
            "shorter" => EditKind::Shorter,
            "longer" => EditKind::Longer,
            "delete" => EditKind::Delete,
            "undo" => EditKind::Undo,
            "redo" => EditKind::Redo,
            _ => return None,
        })
    }
}

/// What an edit needs from the Studio.
#[derive(Clone)]
struct EditCtx {
    api: Arc<Api>,
    opener: Opener,
    dir: PathBuf,
    /// The scenes' ids, in order.
    ids: Arc<Vec<String>>,
    fps: i64,
    selected: Signal<usize>,
    status: Signal<String>,
}

/// Makes one edit on the selected scene through the door, then reads the project again with the
/// playhead where it was. A refused edit is said in the program's words and changes nothing.
fn do_edit(kind: EditKind, ctx: EditCtx) {
    let mut status = ctx.status;
    status.set(text("studio", "editing"));
    spawn(async move {
        let frame = document::eval("return window.__frame ? window.__frame() : 0;")
            .join::<u64>()
            .await
            .unwrap_or(0);
        let at = (*ctx.selected.read()).min(ctx.ids.len().saturating_sub(1));
        let scene = ctx.ids.get(at).cloned().unwrap_or_default();
        // Half a second, in frames: the step a button or a key trims by.
        let step = (ctx.fps / 2).max(1);
        let op = match kind {
            EditKind::Split => Some(topslate_api::EditOp::Split {
                at_frame: frame as i64,
            }),
            EditKind::Shorter | EditKind::Longer => Some(topslate_api::EditOp::Trim {
                scene,
                by_frames: if kind == EditKind::Shorter {
                    -step
                } else {
                    step
                },
                head: false,
            }),
            EditKind::Earlier if at > 0 => Some(topslate_api::EditOp::Move { scene, to: at }),
            EditKind::Later if at + 1 < ctx.ids.len() => {
                Some(topslate_api::EditOp::Move { scene, to: at + 2 })
            }
            EditKind::Earlier | EditKind::Later => {
                status.set(String::new());
                return;
            }
            EditKind::Delete => Some(topslate_api::EditOp::Delete { scene }),
            EditKind::Undo | EditKind::Redo => None,
        };
        let (api, dir) = (ctx.api.clone(), ctx.dir.clone());
        let done = away(move || {
            let result = match (&op, kind) {
                (Some(op), _) => api.edit(&dir, op),
                (None, EditKind::Undo) => api.undo(&dir),
                (None, _) => api.redo(&dir),
            };
            result.map_err(|e| e.to_string()).and_then(|_| {
                let note = text(
                    "studio",
                    match kind {
                        EditKind::Undo => "undone",
                        EditKind::Redo => "redone",
                        _ => "edited",
                    },
                );
                read_project(&api, &dir, frame, note)
            })
        })
        .await;
        match done {
            Some(Ok((source, ready))) => ctx.opener.show(Arc::new(source), Some(ctx.dir), ready),
            Some(Err(why)) => status.set(why),
            None => status.set(text("first_run", "checks_failed")),
        }
    });
}

/// Why a project could not be opened, in the person's words.
fn source_said(e: &SourceError) -> String {
    match e {
        SourceError::NotMadeYet => text("studio", "not_made_yet"),
        SourceError::NotAProject(_) => text("studio", "not_a_project"),
        SourceError::Store(why) | SourceError::Setup(why) => {
            text("studio", "could_not_open").replace("{why}", why)
        }
    }
}

/// The files the Generate screen's history may show, in its order.
#[derive(Clone)]
struct MadeFiles(Arc<std::sync::RwLock<Vec<PathBuf>>>);

/// What kind of file the bytes are, for the web view: a picture or a sound the program made.
fn sniff(bytes: &[u8]) -> &'static str {
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => "image/png",
        [0xFF, 0xD8, ..] => "image/jpeg",
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => "image/webp",
        [b'R', b'I', b'F', b'F', ..] => "audio/wav",
        [b'I', b'D', b'3', ..] | [0xFF, 0xFB, ..] | [0xFF, 0xF3, ..] => "audio/mpeg",
        [_, _, _, _, b'f', b't', b'y', b'p', ..] => "audio/mp4",
        [b'O', b'g', b'g', b'S', ..] => "audio/ogg",
        _ => "application/octet-stream",
    }
}

/// FNV-1a over the bytes: the same fingerprint the page computes from the canvas.
fn fingerprint(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c_9dc5_u32, |h, b| {
        (h ^ u32::from(*b)).wrapping_mul(0x0100_0193)
    })
}

fn main() {
    let title = topslate_brand::DISPLAY_NAME;
    let window = WindowBuilder::new()
        .with_title(title)
        .with_inner_size(dioxus::desktop::tao::dpi::LogicalSize::new(1280.0, 820.0))
        .with_min_inner_size(dioxus::desktop::tao::dpi::LogicalSize::new(900.0, 600.0));
    dioxus::LaunchBuilder::desktop()
        .with_cfg(Config::new().with_window(window))
        .launch(app);
}

/// Whether the command palette is open.
#[derive(Copy, Clone)]
struct PaletteOpen(Signal<bool>);

/// Whether the Studio's Export panel is open (its button, or Cmd-E while the Studio shows).
#[derive(Clone, Copy)]
struct ExportOpen(Signal<bool>);

/// Whether the welcome is still to be done. Asked once, at the start: asking it on every redraw
/// would read the Keychain each time.
#[derive(Copy, Clone)]
struct WelcomePending(Signal<bool>);

/// Which screen is showing.
#[derive(Copy, Clone, PartialEq, Eq)]
enum Screen {
    Home,
    Welcome,
    Studio,
    Generate,
    Models,
    Queue,
    Settings,
}

fn flag(name: &str) -> bool {
    std::env::args().any(|a| a == name || a.starts_with(&format!("{name}=")))
}

/// The command-line program the door runs: next to this one, or the one `TOPSLATE_PROGRAM` names.
fn make_api() -> Api {
    let exe = std::env::var_os("TOPSLATE_PROGRAM")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::current_exe()
                .ok()
                .and_then(|me| me.parent().map(|p| p.join(topslate_brand::BINARY_NAME)))
        })
        .unwrap_or_else(|| PathBuf::from(topslate_brand::BINARY_NAME));
    let mut api = Api::new(exe);
    // A check gives its own projects folder, so it never reads a person's projects.
    if let Some(dir) = std::env::var_os("TOPSLATE_PROJECTS") {
        api = api.with_projects_folder(PathBuf::from(dir));
    }
    match std::env::var_os("TOPSLATE_APP_DATA") {
        Some(dir) => api.with_data_dir(PathBuf::from(dir)),
        None => api,
    }
}

/// Runs `work` off the interface's thread and hands back what it returned.
async fn away<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    tokio::task::spawn_blocking(work).await.ok()
}

fn gigabytes(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / 1e9)
}

const ICONS: &str = include_str!("../../../data/ui/icons.toml");

/// The path of one of our own icons (`data/ui/icons.toml`). An icon that does not exist draws
/// nothing, and the screen audit reports it.
fn icon_path(name: &str) -> String {
    static TABLE: std::sync::OnceLock<toml::Table> = std::sync::OnceLock::new();
    let table = TABLE.get_or_init(|| ICONS.parse().unwrap_or_default());
    table
        .get("icon")
        .and_then(|i| i.get(name))
        .and_then(toml::Value::as_str)
        .unwrap_or_default()
        .to_string()
}

/// An icon beside words: hidden from a screen reader, which reads the words.
#[component]
fn Icon(name: String, big: Option<bool>) -> Element {
    let class = if big == Some(true) { "svg big" } else { "svg" };
    rsx! {
        svg { class: "{class}", view_box: "0 0 24 24", "aria-hidden": "true", "data-icon": "{name}",
            path { d: "{icon_path(&name)}" }
        }
    }
}

fn app() -> Element {
    let api = use_context_provider(|| Arc::new(make_api()));
    // The measurements and the screen audit look at the built-in sample; a person opens a project.
    let shared = use_hook(|| Shared(Arc::new(std::sync::RwLock::new(None))));
    let first = use_hook({
        let shared = shared.clone();
        move || {
            // The screen audit can be given a real project, so the Studio and Generate are checked
            // as a person sees them.
            if flag("--check-screens")
                && let Some(dir) = std::env::var_os("TOPSLATE_CHECK_PROJECT").map(PathBuf::from)
                && let Ok(source) = Ffmpeg::locate()
                    .map_err(|e| e.to_string())
                    .and_then(|f| ProjectSource::open(&dir, f).map_err(|e| e.to_string()))
            {
                let source = Arc::new(source);
                if let Ok(mut held) = shared.0.write() {
                    *held = Some(source.clone());
                }
                return Some(Opened {
                    source,
                    dir: Some(dir),
                    version: 0,
                    problems: Vec::new(),
                    at_frame: 0,
                    can: topslate_api::EditDone {
                        can_undo: false,
                        can_redo: false,
                    },
                    note: String::new(),
                });
            }
            if let Some(n) = timeline_clips() {
                let source = Arc::new(timeline_source(n));
                if let Ok(mut held) = shared.0.write() {
                    *held = Some(source.clone());
                }
                return Some(Opened {
                    source,
                    dir: None,
                    version: 0,
                    problems: Vec::new(),
                    at_frame: 0,
                    can: topslate_api::EditDone {
                        can_undo: false,
                        can_redo: false,
                    },
                    note: String::new(),
                });
            }
            if flag("--measure") || flag("--check-screens") {
                let source = Arc::new(demo_source());
                if let Ok(mut held) = shared.0.write() {
                    *held = Some(source.clone());
                }
                Some(Opened {
                    source,
                    dir: None,
                    version: 0,
                    problems: Vec::new(),
                    at_frame: 0,
                    can: topslate_api::EditDone {
                        can_undo: false,
                        can_redo: false,
                    },
                    note: String::new(),
                })
            } else {
                None
            }
        }
    });
    let slot = use_signal(|| first.clone());
    let mut screen = use_signal(|| {
        if flag("--measure") || timeline_clips().is_some() {
            Screen::Studio
        } else {
            Screen::Home
        }
    });
    use_context_provider(|| Opener {
        slot,
        shared: shared.clone(),
        nav: screen,
        api: api.clone(),
    });
    let for_frames = shared.clone();
    use_asset_handler("frame", move |request, responder| {
        let number = request
            .uri()
            .path()
            .trim_start_matches("/frame/")
            .parse()
            .unwrap_or(0);
        let Some(source) = for_frames.current() else {
            if let Ok(reply) = Response::builder().status(404).body(Vec::new()) {
                responder.respond(reply);
            }
            return;
        };
        // Drawn off the interface's thread: the window stays quick whatever a frame costs.
        std::thread::spawn(move || {
            let reply = match source.frame(number) {
                Ok(frame) => Response::builder()
                    .header("content-type", "application/octet-stream")
                    .header("x-width", frame.size.width.to_string())
                    .header("x-height", frame.size.height.to_string())
                    .body(frame.rgba),
                Err(e) => Response::builder()
                    .status(500)
                    .body(e.to_string().into_bytes()),
            };
            if let Ok(reply) = reply {
                responder.respond(reply);
            }
        });
    });
    // Files the Generate screen's history shows, by their place in its list. Only these are served.
    let made = use_context_provider(|| MadeFiles(Arc::new(std::sync::RwLock::new(Vec::new()))));
    use_asset_handler("made", move |request, responder| {
        let file = request
            .uri()
            .path()
            .trim_start_matches("/made/")
            .parse::<usize>()
            .ok()
            .and_then(|n| made.0.read().ok().and_then(|list| list.get(n).cloned()));
        std::thread::spawn(move || {
            let reply = match file.and_then(|f| std::fs::read(f).ok()) {
                Some(bytes) => Response::builder()
                    .header("content-type", sniff(&bytes))
                    .body(bytes),
                None => Response::builder().status(404).body(Vec::new()),
            };
            if let Ok(reply) = reply {
                responder.respond(reply);
            }
        });
    });
    let for_mix = shared.clone();
    use_asset_handler("mix.wav", move |_, responder| {
        let reply = match for_mix.current() {
            Some(source) => Response::builder()
                .header("content-type", "audio/wav")
                .body(source.mix().to_vec()),
            None => Response::builder().status(404).body(Vec::new()),
        };
        if let Ok(reply) = reply {
            responder.respond(reply);
        }
    });

    // The window opens on Home: asking whether the welcome is still to be done reads the Keychain,
    // which can wait on a system permission dialog (every new build raises one), and a window must
    // never wait on that. The answer comes back in the background; if the key is still to be asked
    // for, the welcome opens then (once, and only if the person has not moved on).
    let mut pending = use_signal(|| false);
    use_context_provider(|| WelcomePending(pending));
    {
        let api = api.clone();
        use_effect(move || {
            if flag("--measure") || timeline_clips().is_some() {
                return;
            }
            let api = api.clone();
            spawn(async move {
                if away(move || api.needs_welcome()).await == Some(true) {
                    pending.set(true);
                    if *screen.read() == Screen::Home {
                        screen.set(Screen::Welcome);
                    }
                }
            });
        });
    }
    let mut palette = use_signal(|| false);
    use_context_provider(|| PaletteOpen(palette));
    let mut export_open = use_signal(|| false);
    use_context_provider(|| ExportOpen(export_open));
    use_effect(move || {
        // Cmd-K (or Ctrl-K) opens the command palette from anywhere. The page remembers what had
        // the focus, so closing the palette gives it back.
        let mut keys = document::eval(
            "window.addEventListener('keydown', function (e) {\
               if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {\
                 e.preventDefault();\
                 window.__before = document.activeElement;\
                 dioxus.send('palette');\
               }\
               if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'e') {\
                 e.preventDefault();\
                 window.__before = document.activeElement;\
                 dioxus.send('export');\
               }\
             });",
        );
        spawn(async move {
            while let Ok(key) = keys.recv::<String>().await {
                if key == "export" {
                    // Cmd-E exports the project the Studio shows; elsewhere there is nothing to export.
                    if *screen.read() == Screen::Studio {
                        export_open.set(true);
                    }
                    continue;
                }
                let open = *palette.read();
                palette.set(!open);
            }
        });
    });
    use_effect(move || {
        // Come to the front: a window that is not shown is not painted, and the page stops keeping time.
        let window = dioxus::desktop::window();
        window.set_visible(true);
        window.set_focus();
    });
    use_effect(move || {
        if !flag("--check-screens") {
            return;
        }
        // Audit every screen in the real web view and print what was found.
        let config = serde_json::json!({
            "screens": ["home", "welcome", "studio", "generate", "models", "settings", "queue"],
            "loading": [text("settings", "loading"), text("queue", "loading")],
            "panels": [{"screen": "studio", "open": "open-export", "close": "close-export", "id": "studio-export"}],
        });
        let mut run = document::eval(&format!("({CHECK})({config})"));
        spawn(async move {
            if let Ok(seen) = run.recv::<serde_json::Value>().await {
                println!("{seen}");
                std::process::exit(0);
            }
        });
        std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_secs(60));
            println!("{{\"error\": \"the screens did not answer\"}}");
            std::process::exit(2);
        });
    });

    rsx! {
        style { {THEME} }
        div { class: "shell",
            Rail { screen }
            div { class: "main",
                TopBar { screen }
                div { class: "screen",
                    match *screen.read() {
                        Screen::Home => rsx! { HomeScreen {} },
                        Screen::Welcome => rsx! { Welcome { screen } },
                        Screen::Studio => rsx! { StudioScreen {} },
                        Screen::Generate => rsx! { GenerateScreen {} },
                        Screen::Models => rsx! { ModelsScreen {} },
                        Screen::Queue => rsx! { QueueScreen {} },
                        Screen::Settings => rsx! { SettingsScreen {} },
                    }
                }
            }
        }
        if *palette.read() {
            Palette { screen }
        }
    }
}

/// The screens the rail and the palette know, with the icon and the id each goes by. The welcome
/// is listed only until the first run is over.
fn screens(welcome_pending: bool) -> Vec<(Screen, &'static str, &'static str)> {
    [
        (Screen::Home, "home", "home"),
        (Screen::Welcome, "welcome", "key"),
        (Screen::Studio, "studio", "studio"),
        (Screen::Generate, "generate", "generate"),
        (Screen::Models, "models", "models"),
        (Screen::Queue, "queue", "queue"),
        (Screen::Settings, "settings", "settings"),
    ]
    .into_iter()
    .filter(|(s, _, _)| *s != Screen::Welcome || welcome_pending)
    .collect()
}

#[component]
fn Rail(screen: Signal<Screen>) -> Element {
    let pending = use_context::<WelcomePending>().0;
    let items: Vec<(Screen, &str, &str, String)> = screens(*pending.read())
        .into_iter()
        .map(|(s, id, icon)| (s, id, icon, text("nav", id)))
        .collect();
    let mark = topslate_brand::DISPLAY_NAME
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_default();
    rsx! {
        nav { class: "rail", "aria-label": text("nav", "label"),
            div { class: "mark", "aria-hidden": "true", "{mark}" }
            for (item, id, icon, label) in items {
                button {
                    key: "{id}",
                    id: "nav-{id}",
                    r#type: "button",
                    class: "item",
                    "aria-current": if *screen.read() == item { "page" },
                    onclick: move |_| screen.set(item),
                    Icon { name: icon.to_string(), big: true }
                    span { "{label}" }
                }
            }
        }
    }
}

#[component]
fn TopBar(screen: Signal<Screen>) -> Element {
    let api = use_context::<Arc<Api>>();
    let mut palette = use_context::<PaletteOpen>().0;
    let pending = use_context::<WelcomePending>().0;
    let here = screens(*pending.read())
        .into_iter()
        .find(|(s, _, _)| *s == *screen.read())
        .map(|(_, id, _)| text("nav", id))
        .unwrap_or_default();
    // Today's spending, read again whenever the bar is drawn (a change of screen, say).
    let day = api.caps().day.to_string();
    let spent = api.spent_today().unwrap_or(Micros::ZERO).to_string();
    let cost = text("shell", "cost")
        .replace("{spent}", &spent)
        .replace("{day}", &day);
    let cost_label = text("shell", "cost_label")
        .replace("{spent}", &spent)
        .replace("{day}", &day);
    let mut to_queue = screen;
    rsx! {
        header { class: "topbar",
            span { class: "title", "{here}" }
            span { class: "grow" }
            button {
                r#type: "button",
                class: "chip",
                id: "open-palette",
                onclick: move |_| {
                    let _ = document::eval("window.__before = document.activeElement;");
                    palette.set(true);
                },
                Icon { name: "search".to_string() }
                span { {text("shell", "search")} }
                kbd { "⌘K" }
            }
            button {
                r#type: "button",
                class: "chip",
                id: "cost-chip",
                "aria-label": "{cost_label}",
                onclick: move |_| to_queue.set(Screen::Queue),
                Icon { name: "coin".to_string() }
                span { "{cost}" }
            }
        }
    }
}

/// Closes the palette and gives the focus back to what had it.
fn close_palette(mut open: Signal<bool>) {
    open.set(false);
    let _ = document::eval(
        "if (window.__before && window.__before.focus) { window.__before.focus(); }",
    );
}

#[component]
fn Palette(screen: Signal<Screen>) -> Element {
    let open = use_context::<PaletteOpen>().0;
    let pending = use_context::<WelcomePending>().0;
    let mut query = use_signal(String::new);
    let mut chosen = use_signal(|| 0_usize);
    use_effect(move || {
        let _ = document::eval(
            "var i = document.getElementById('palette-input'); if (i) { i.focus(); }",
        );
    });
    let asked = query.read().to_lowercase();
    let shown: Vec<(Screen, &str, String)> = screens(*pending.read())
        .into_iter()
        .map(|(s, id, icon)| (s, icon, text("palette", &format!("open_{id}"))))
        .filter(|(_, _, label)| asked.is_empty() || label.to_lowercase().contains(&asked))
        .collect();
    let last = shown.len().saturating_sub(1);
    let at = (*chosen.read()).min(last);
    let targets: Vec<Screen> = shown.iter().map(|(s, _, _)| *s).collect();
    let none = shown.is_empty();
    rsx! {
        div { class: "scrim", onclick: move |_| close_palette(open),
            div {
                class: "palette",
                role: "dialog",
                "aria-modal": "true",
                "aria-label": text("palette", "label"),
                onclick: move |e| e.stop_propagation(),
                input {
                    id: "palette-input",
                    r#type: "text",
                    role: "combobox",
                    autocomplete: "off",
                    placeholder: text("palette", "placeholder"),
                    "aria-expanded": "true",
                    "aria-controls": "palette-list",
                    "aria-activedescendant": if none { "" } else { "palette-opt-{at}" },
                    value: "{query}",
                    oninput: move |e| {
                        query.set(e.value());
                        chosen.set(0);
                    },
                    onkeydown: move |e| match e.key() {
                        Key::ArrowDown => chosen.set((at + 1).min(last)),
                        Key::ArrowUp => chosen.set(at.saturating_sub(1)),
                        Key::Enter => {
                            if let Some(target) = targets.get(at) {
                                screen.set(*target);
                            }
                            close_palette(open);
                        }
                        Key::Escape => close_palette(open),
                        // The palette is modal: the one field is the only place the focus can be.
                        Key::Tab => e.prevent_default(),
                        _ => {}
                    },
                }
                if none {
                    p { class: "none", role: "status", {text("palette", "none")} }
                }
                ul { id: "palette-list", role: "listbox",
                    for (i, (target, icon, label)) in shown.into_iter().enumerate() {
                        li {
                            key: "{i}",
                            id: "palette-opt-{i}",
                            role: "option",
                            "aria-selected": if i == at { "true" } else { "false" },
                            onclick: move |_| {
                                screen.set(target);
                                close_palette(open);
                            },
                            Icon { name: icon.to_string() }
                            span { "{label}" }
                            span { class: "hint", {text("palette", "go")} }
                        }
                    }
                }
            }
        }
    }
}

/// A colour for a project's tile, from its title, so each project looks like itself.
fn tile_colour(title: &str) -> String {
    let hash = title.bytes().fold(2_166_136_261_u32, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(16_777_619)
    });
    format!("hsl({} 28% 24%)", hash % 360)
}

/// A door error in the person's words: the ones the person causes are worded from `en.toml`.
fn said(e: &topslate_api::ApiError) -> String {
    use topslate_api::{ApiError, IdeaProblem};
    match e {
        ApiError::BadIdea(IdeaProblem::Empty) => text("home", "idea_empty"),
        ApiError::BadIdea(IdeaProblem::TooLong { max }) => {
            text("home", "idea_long").replace("{max}", &max.to_string())
        }
        other => other.to_string(),
    }
}

fn minutes(millis: i64) -> String {
    let seconds = millis / 1000;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// Home's choices, all signals, so a handler can copy them.
#[derive(Clone, Copy)]
struct HomeChoices {
    vertical: Signal<bool>,
    ai_script: Signal<bool>,
    /// `en`, `hi` or `mr`.
    language: Signal<&'static str>,
    /// Gemini (priced) instead of the free placeholders.
    paid: Signal<bool>,
}

/// What a project card needs from Home.
#[derive(Clone, Copy)]
struct CardEnv {
    making: Signal<Option<PathBuf>>,
    projects: Resource<Listing>,
    note: Signal<Option<(PathBuf, String)>>,
    /// A video's price waiting for the person's yes, on its card.
    confirm: Signal<Option<(PathBuf, Micros)>>,
    choices: HomeChoices,
}

fn progress_words(p: topslate_api::Progress) -> String {
    match p {
        topslate_api::Progress::Made { count } => {
            text("home", "progress_made").replace("{n}", &count.to_string())
        }
        topslate_api::Progress::Rendering { done, total } => {
            let pct = (done * 100).checked_div(total).unwrap_or(0);
            text("home", "progress_render").replace("{pct}", &pct.to_string())
        }
    }
}

/// Makes a card's video with Home's choices: `approval` is the person's yes to a price shown.
/// Progress is said on the card as it comes.
fn start_video(api: Arc<Api>, dir: PathBuf, mut env: CardEnv, approval: Option<Micros>) {
    let choices = topslate_api::VideoChoices {
        maker: if *env.choices.paid.read() {
            GenModel::Provider
        } else {
            GenModel::StandIn
        },
        language: Some(env.choices.language.read().to_string()),
        voice: None,
    };
    env.making.set(Some(dir.clone()));
    env.confirm.set(None);
    env.note.set(Some((dir.clone(), text("home", "making"))));
    spawn(async move {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let there = dir.clone();
        let work = away(move || {
            api.make_video(&there, &choices, approval, |p| {
                let _ = tx.send(p);
            })
        });
        tokio::pin!(work);
        let result = loop {
            tokio::select! {
                Some(p) = rx.recv() => env.note.set(Some((dir.clone(), progress_words(p)))),
                done = &mut work => break done,
            }
        };
        env.making.set(None);
        match result {
            Some(Ok(topslate_api::VideoAnswer::Made(video))) => {
                let words = if video.spent > Micros::ZERO {
                    text("home", "made_paid").replace("{price}", &video.spent.to_string())
                } else {
                    text("home", "made")
                };
                env.note.set(Some((dir, words)));
            }
            Some(Ok(topslate_api::VideoAnswer::NeedsYes { estimate })) => {
                env.note.set(None);
                env.confirm.set(Some((dir, estimate)));
            }
            Some(Err(e)) => env.note.set(Some((dir, said(&e)))),
            None => env
                .note
                .set(Some((dir, text("first_run", "checks_failed")))),
        }
        env.projects.restart();
    });
}

/// A row of two or three choices, one of them pressed.
fn choice_row<T: Copy + PartialEq + 'static>(
    label: String,
    mut value: Signal<T>,
    options: Vec<(T, String)>,
) -> Element {
    let now = *value.read();
    rsx! {
        div { class: "choice",
            span { class: "label", "{label}" }
            div { class: "segmented", role: "group", "aria-label": "{label}",
                for (n, (v, words)) in options.into_iter().enumerate() {
                    button {
                        key: "{n}",
                        r#type: "button",
                        "aria-pressed": if v == now { "true" } else { "false" },
                        onclick: move |_| value.set(v),
                        "{words}"
                    }
                }
            }
        }
    }
}

#[component]
fn HomeScreen() -> Element {
    let api = use_context::<Arc<Api>>();
    let opener = use_context::<Opener>();
    let mut idea = use_signal(String::new);
    let mut status = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let making = use_signal(|| None::<PathBuf>);
    let note = use_signal(|| None::<(PathBuf, String)>);
    let confirm = use_signal(|| None::<(PathBuf, Micros)>);
    let choices = HomeChoices {
        vertical: use_signal(|| false),
        ai_script: use_signal(|| false),
        language: use_signal(|| "en"),
        paid: use_signal(|| false),
    };
    // The AI writer's price, waiting for the person's yes: the project and the price.
    let mut script_confirm = use_signal(|| None::<(PathBuf, Micros)>);
    let mut projects = {
        let api = api.clone();
        use_resource(move || {
            let api = api.clone();
            async move {
                away(move || {
                    let root = api.projects_folder();
                    let _ = std::fs::create_dir_all(&root);
                    api.projects(&root).map(|cards| {
                        cards
                            .into_iter()
                            .map(|c| {
                                let picture =
                                    c.thumbnail.as_deref().and_then(Api::picture_data_url);
                                (c, picture)
                            })
                            .collect::<Vec<_>>()
                    })
                })
                .await
            }
        })
    };

    let create = {
        let api = api.clone();
        move |_| {
            let typed = idea.read().clone();
            busy.set(true);
            status.set(text("home", "writing"));
            let api = api.clone();
            let shape = if *choices.vertical.read() {
                topslate_api::Shape::Vertical
            } else {
                topslate_api::Shape::Landscape
            };
            let ai = *choices.ai_script.read();
            spawn(async move {
                let root = api.projects_folder();
                let maker = api.clone();
                let result = away(move || {
                    maker.create_project(&root, &typed, &topslate_api::CreateChoices { shape })
                })
                .await;
                busy.set(false);
                match result {
                    Some(Ok(created)) => {
                        status.set(text("home", "created").replace("{title}", &created.title));
                        idea.set(String::new());
                        projects.restart();
                        if ai {
                            // The person's own words stay the script until they say yes to the price.
                            status.set(text("home", "asking_price"));
                            let dir = created.dir.clone();
                            let asked =
                                away(move || api.write_script(&dir, GenModel::Provider, None))
                                    .await;
                            match asked {
                                Some(Ok(topslate_api::StepAnswer::NeedsYes { estimate })) => {
                                    status.set(
                                        text("home", "script_price")
                                            .replace("{price}", &estimate.to_string()),
                                    );
                                    script_confirm.set(Some((created.dir, estimate)));
                                }
                                Some(Ok(topslate_api::StepAnswer::Done { spent })) => status.set(
                                    text("home", "script_written")
                                        .replace("{price}", &spent.to_string()),
                                ),
                                Some(Err(e)) => status
                                    .set(text("home", "script_failed").replace("{why}", &said(&e))),
                                None => status.set(text("first_run", "checks_failed")),
                            }
                        }
                    }
                    Some(Err(e)) => status.set(said(&e)),
                    None => status.set(text("first_run", "checks_failed")),
                }
            });
        }
    };

    rsx! {
        main { class: "page",
            h1 { {text("home", "heading")} }
            section { class: "card prompt",
                label { class: "visually-hidden", r#for: "idea", {text("home", "prompt_label")} }
                textarea {
                    id: "idea",
                    placeholder: text("home", "placeholder"),
                    value: "{idea}",
                    oninput: move |e| idea.set(e.value()),
                }
                div { class: "row",
                    span { class: "muted", {text("home", "note")} }
                    span { style: "flex: 1" }
                    button { r#type: "button", class: "btn", disabled: *busy.read(), onclick: create,
                        Icon { name: "generate".to_string() }
                        {text("home", "create")}
                    }
                }
                div { class: "choices", role: "group", "aria-label": text("home", "choices_label"),
                    {choice_row(text("home", "shape"), choices.vertical, vec![(false, text("home", "shape_wide")), (true, text("home", "shape_tall"))])}
                    {choice_row(text("home", "script_by"), choices.ai_script, vec![(false, text("home", "script_own")), (true, text("home", "script_ai"))])}
                    {choice_row(text("home", "language"), choices.language, vec![("en", text("home", "lang_en")), ("hi", text("home", "lang_hi")), ("mr", text("home", "lang_mr"))])}
                    {choice_row(text("home", "maker"), choices.paid, vec![(false, text("home", "maker_free")), (true, text("home", "maker_paid"))])}
                }
                p { class: "status", role: "status", "aria-live": "polite", "{status}" }
                if let Some((dir, price)) = script_confirm.read().clone() {
                    div { class: "row",
                        button {
                            r#type: "button",
                            class: "btn warm",
                            onclick: {
                                let api = api.clone();
                                move |_| {
                                    let (api, dir) = (api.clone(), dir.clone());
                                    script_confirm.set(None);
                                    status.set(text("home", "script_writing"));
                                    spawn(async move {
                                        let done = away(move || api.write_script(&dir, GenModel::Provider, Some(price))).await;
                                        match done {
                                            Some(Ok(topslate_api::StepAnswer::Done { spent })) => {
                                                status.set(text("home", "script_written").replace("{price}", &spent.to_string()));
                                                projects.restart();
                                            }
                                            Some(Ok(topslate_api::StepAnswer::NeedsYes { estimate })) => {
                                                status.set(text("home", "script_price").replace("{price}", &estimate.to_string()));
                                            }
                                            Some(Err(e)) => status.set(text("home", "script_failed").replace("{why}", &said(&e))),
                                            None => status.set(text("first_run", "checks_failed")),
                                        }
                                    });
                                }
                            },
                            {text("home", "script_yes").replace("{price}", &price.to_string())}
                        }
                        button {
                            r#type: "button",
                            class: "btn secondary",
                            onclick: move |_| {
                                script_confirm.set(None);
                                status.set(text("home", "script_kept"));
                            },
                            {text("home", "script_keep")}
                        }
                    }
                }
            }
            section {
                h2 { {text("home", "start")} }
                div { class: "starts",
                    button {
                        r#type: "button",
                        class: "start",
                        onclick: move |_| {
                            let _ = document::eval("var i = document.getElementById('idea'); if (i) { i.focus(); }");
                        },
                        Icon { name: "bulb".to_string() }
                        span { class: "name", {text("home", "idea")} }
                        " "
                        span { class: "sub", {text("home", "idea_sub")} }
                    }
                    for (icon, name, sub) in [("script", "script", "script_sub"), ("scissors", "footage", "footage_sub"), ("photo", "image", "image_sub"), ("link", "link", "link_sub")] {
                        div { key: "{name}", class: "start soon",
                            Icon { name: icon.to_string() }
                            span { class: "name", {text("home", name)} }
                            span { class: "sub", {text("home", sub)} " · " {text("home", "soon")} }
                        }
                    }
                }
            }
            section {
                h2 { {text("home", "recent")} }
                match &*projects.read_unchecked() {
                    None => rsx! { p { class: "muted", role: "status", {text("home", "loading")} } },
                    Some(Some(Ok(found))) if found.is_empty() => rsx! {
                        div { class: "card empty",
                            div { class: "big", {text("home", "empty_title")} }
                            div { {text("home", "empty_text")} }
                        }
                    },
                    Some(Some(Ok(found))) => rsx! {
                        div { class: "projects",
                            for (card, picture) in found.clone() {
                                {project_card(card, picture, api.clone(), CardEnv { making, projects, note, confirm, choices }, opener.clone())}
                            }
                        }
                    },
                    Some(Some(Err(e))) => rsx! { p { role: "alert", "{e}" } },
                    Some(None) => rsx! { p { role: "alert", {text("first_run", "checks_failed")} } },
                }
            }
        }
    }
}

/// What the Home screen's project list holds: each card with its picture, or the reason there is none.
type Listing =
    Option<Result<Vec<(topslate_api::ProjectCard, Option<String>)>, topslate_api::ApiError>>;

fn project_card(
    card: topslate_api::ProjectCard,
    picture: Option<String>,
    api: Arc<Api>,
    env: CardEnv,
    opener: Opener,
) -> Element {
    let (making, mut note, mut confirm) = (env.making, env.note, env.confirm);
    let dir = card.dir.clone();
    // What happened to this card is said on the card, where the person is looking.
    let said_here = note
        .read()
        .as_ref()
        .filter(|(at, words)| *at == card.dir && !words.is_empty())
        .map(|(_, words)| words.clone());
    let busy_here = making.read().as_ref() == Some(&card.dir);
    let meta = if card.problem.is_some() {
        text("home", "problem")
    } else {
        format!(
            "{} · {} · {}",
            text("home", "scenes").replace("{n}", &card.scenes.to_string()),
            minutes(card.millis),
            if card.rendered {
                text("home", "ready")
            } else {
                text("home", "draft")
            }
        )
    };
    let colour = tile_colour(&card.title);
    let initial = card
        .title
        .chars()
        .next()
        .map(|c| c.to_string())
        .unwrap_or_default();
    let make = {
        let (api, dir) = (api.clone(), dir.clone());
        move |_| start_video(api.clone(), dir.clone(), env, None)
    };
    let price_here = confirm
        .read()
        .as_ref()
        .filter(|(at, _)| *at == card.dir)
        .map(|(_, price)| *price);
    let yes = {
        let (api, dir) = (api.clone(), dir.clone());
        move |_| start_video(api.clone(), dir.clone(), env, price_here)
    };
    let open = {
        let dir = dir.clone();
        move |_| {
            let here = dir.clone();
            opener.open(dir.clone(), move |words| {
                note.set(Some((here.clone(), words)))
            });
        }
    };
    let open_class = if card.rendered {
        "btn"
    } else {
        "btn secondary"
    };
    rsx! {
        article { key: "{card.dir.display()}", class: "project",
            div { class: "thumb", style: "background: {colour}",
                if let Some(src) = picture {
                    img { src: "{src}", alt: text("home", "thumb_alt") }
                } else {
                    span { "aria-hidden": "true", "{initial}" }
                }
            }
            div { class: "title", "{card.title}" }
            div { class: if card.problem.is_some() { "meta warm" } else { "meta" }, "{meta}" }
            if let Some(why) = card.problem.clone() {
                div { class: "meta", "{why}" }
            } else if let Some(video) = card.video.clone() {
                div { class: "row",
                    if card.made {
                        button { r#type: "button", class: "{open_class}", onclick: open, {text("home", "open")} }
                    }
                    button {
                        r#type: "button",
                        class: "btn secondary",
                        onclick: move |_| {
                            let _ = std::process::Command::new("open").arg("-R").arg(&video).spawn();
                        },
                        {text("home", "show")}
                    }
                }
            } else {
                div { class: "row",
                    button { r#type: "button", class: "btn", disabled: busy_here, onclick: make,
                        {if busy_here { text("home", "making") } else { text("home", "make") }}
                    }
                    // Something must be made before the Studio has anything to show.
                    if card.made {
                        button { r#type: "button", class: "{open_class}", onclick: open, {text("home", "open")} }
                    }
                }
            }
            if let Some(words) = said_here {
                p { class: "meta card-note", role: "status", "{words}" }
            }
            if let Some(price) = price_here {
                div { class: "confirm",
                    p { {text("home", "video_price").replace("{price}", &price.to_string())} }
                    div { class: "row",
                        button { r#type: "button", class: "btn warm", onclick: yes,
                            {text("home", "video_yes").replace("{price}", &price.to_string())}
                        }
                        button {
                            r#type: "button",
                            class: "btn secondary",
                            onclick: move |_| confirm.set(None),
                            {text("home", "video_cancel")}
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn Welcome(screen: Signal<Screen>) -> Element {
    let api = use_context::<Arc<Api>>();
    let mut pending = use_context::<WelcomePending>().0;
    let mut typed = use_signal(String::new);
    let mut status = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut video = use_signal(|| None::<PathBuf>);

    let keep = {
        let api = api.clone();
        move |_| {
            // The key leaves the field at once: the window does not hold it any longer than this.
            let key = std::mem::take(&mut *typed.write());
            let api = api.clone();
            spawn(async move {
                let result = away(move || {
                    api.set_key(KeyProvider::Gemini, &key)?;
                    api.mark_first_run_done()
                })
                .await;
                match result {
                    Some(Ok(())) => {
                        status.set(text("first_run", "kept"));
                        pending.set(false);
                        screen.set(Screen::Home);
                    }
                    Some(Err(e)) => status.set(e.to_string()),
                    None => status.set(text("first_run", "checks_failed")),
                }
            });
        }
    };
    let try_free = {
        let api = api.clone();
        move |_| {
            busy.set(true);
            status.set(text("first_run", "making"));
            let api = api.clone();
            spawn(async move {
                let folder =
                    std::env::temp_dir().join(format!("{}-first", topslate_brand::BINARY_NAME));
                let result = away(move || {
                    let first = api.first_video(&folder)?;
                    api.mark_first_run_done()?;
                    Ok::<_, topslate_api::ApiError>(first)
                })
                .await;
                busy.set(false);
                match result {
                    Some(Ok(first)) => {
                        pending.set(false);
                        let path = first.video.display().to_string();
                        status.set(if first.passed {
                            text("first_run", "ready").replace("{path}", &path)
                        } else {
                            text("first_run", "checks_failed")
                        });
                        video.set(Some(first.video));
                    }
                    Some(Err(e)) => status.set(e.to_string()),
                    None => status.set(text("first_run", "checks_failed")),
                }
            });
        }
    };

    rsx! {
        main { class: "page",
            h1 { {text("first_run", "heading")} }
            p { class: "muted", {text("first_run", "intro")} }
            section { class: "card",
                div { class: "field",
                    label { r#for: "key", {text("first_run", "key_label")} }
                    input {
                        id: "key",
                        r#type: "password",
                        autocomplete: "off",
                        value: "{typed}",
                        oninput: move |e| typed.set(e.value()),
                    }
                }
                div { class: "row",
                    button { r#type: "button", class: "btn", disabled: *busy.read(), onclick: keep,
                        Icon { name: "key".to_string() }
                        {text("first_run", "keep")}
                    }
                    button { r#type: "button", class: "btn secondary", disabled: *busy.read(), onclick: try_free,
                        Icon { name: "play".to_string() }
                        {text("first_run", "try_free")}
                    }
                }
                p { class: "status", role: "status", "aria-live": "polite", "{status}" }
                if let Some(path) = video.read().clone() {
                    div { class: "row",
                        button {
                            r#type: "button",
                            class: "btn secondary",
                            onclick: move |_| {
                                let _ = std::process::Command::new("open").arg("-R").arg(&path).spawn();
                            },
                            {text("first_run", "show")}
                        }
                        button {
                            r#type: "button",
                            class: "btn",
                            onclick: move |_| screen.set(Screen::Home),
                            {text("nav", "home")}
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn SettingsScreen() -> Element {
    let api = use_context::<Arc<Api>>();
    let mut note = use_signal(String::new);
    let mut typed = use_signal(String::new);
    let mut health = {
        let api = api.clone();
        use_resource(move || {
            let api = api.clone();
            async move { away(move || (api.health(), api.free_bytes())).await }
        })
    };
    // The key is its own question: reading it can wait on the Keychain's permission dialog, and the
    // health checks must not wait with it.
    let mut keys = {
        let api = api.clone();
        use_resource(move || {
            let api = api.clone();
            async move { away(move || api.key_state(KeyProvider::Gemini)).await }
        })
    };
    let caps = api.caps();
    let limits = text("settings", "limits_text")
        .replace("{project}", &caps.project.to_string())
        .replace("{day}", &caps.day.to_string());

    let remove = {
        let api = api.clone();
        move |_| {
            let api = api.clone();
            spawn(async move {
                let done = away(move || api.remove_key(KeyProvider::Gemini)).await;
                match done {
                    Some(Ok(())) => note.set(text("settings", "key_removed")),
                    Some(Err(e)) => note.set(e.to_string()),
                    None => {}
                }
                keys.restart();
            });
        }
    };

    let add = {
        let api = api.clone();
        move |_| {
            // The key leaves the field at once: the window does not hold it any longer than this.
            let key = std::mem::take(&mut *typed.write());
            let api = api.clone();
            spawn(async move {
                let done = away(move || api.set_key(KeyProvider::Gemini, &key)).await;
                match done {
                    Some(Ok(())) => note.set(text("first_run", "kept")),
                    Some(Err(e)) => note.set(e.to_string()),
                    None => {}
                }
                keys.restart();
            });
        }
    };

    rsx! {
        main { class: "page",
            h1 { {text("settings", "heading")} }
            match &*health.read_unchecked() {
                None => rsx! { p { role: "status", {text("settings", "loading")} } },
                Some(None) => rsx! { p { role: "alert", {text("first_run", "checks_failed")} } },
                Some(Some((checked, free))) => rsx! {
                    section { class: "card",
                        h2 { {text("settings", "health")} }
                        match checked {
                            Ok(found) => rsx! {
                                ul { class: "checks",
                                    for check in found.checks.clone() {
                                        li { key: "{check.id}", class: "check",
                                            span { class: if check.ok { "mark ok" } else { "mark warn" },
                                                Icon { name: (if check.ok { "check" } else { "alert" }).to_string() }
                                            }
                                            div { class: "what",
                                                span { class: "name",
                                                    {try_text("health_labels", &check.id).unwrap_or_else(|| check.id.clone())}
                                                }
                                                span { class: if check.ok { "state ok" } else { "state warn" },
                                                    {if check.ok { text("settings", "health_ok") } else { text("settings", "health_bad") }}
                                                }
                                                if !check.ok {
                                                    details {
                                                        summary { {text("health_notes", "more")} }
                                                        p { class: "muted", "{check.detail}" }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            },
                            Err(e) => rsx! { p { role: "alert", "{e}" } },
                        }
                        div { class: "row",
                            button { r#type: "button", class: "btn secondary", onclick: move |_| health.restart(), {text("settings", "check_again")} }
                        }
                    }
                    section { class: "card",
                        h2 { {text("settings", "keys")} }
                        match &*keys.read_unchecked() {
                            None => rsx! { p { role: "status", {text("settings_keys", "waiting")} } },
                            Some(Some(Ok(KeyState::Stored))) => rsx! {
                                p { {text("settings", "key_kept")} }
                                div { class: "row",
                                    button { r#type: "button", class: "btn secondary", onclick: remove, {text("settings", "key_remove")} }
                                }
                            },
                            Some(Some(Err(e))) => rsx! { p { role: "alert", "{e}" } },
                            _ => rsx! {
                                p { {text("settings", "key_missing")} }
                                div { class: "field",
                                    label { r#for: "settings-key", {text("first_run", "key_label")} }
                                    input {
                                        id: "settings-key",
                                        r#type: "password",
                                        autocomplete: "off",
                                        value: "{typed}",
                                        oninput: move |e| typed.set(e.value()),
                                    }
                                }
                                div { class: "row",
                                    button { r#type: "button", class: "btn", onclick: add, {text("first_run", "keep")} }
                                }
                            },
                        }
                        p { class: "status", role: "status", "aria-live": "polite", "{note}" }
                    }
                    section { class: "card",
                        h2 { {text("settings", "limits")} }
                        p { "{limits}" }
                    }
                    section { class: "card",
                        h2 { {text("settings", "disk")} }
                        match free {
                            Ok(bytes) => rsx! { p { {text("settings", "disk_text").replace("{free}", &gigabytes(*bytes))} } },
                            Err(e) => rsx! { p { role: "alert", "{e}" } },
                        }
                    }
                    section { class: "card",
                        h2 { {text("keys", "heading")} }
                        ul { class: "checks",
                            li { kbd { "⌘K" } " " {text("keys", "palette")} }
                            li { kbd { "Space" } " " {text("keys", "play")} }
                            li { kbd { "←  →" } " " {text("keys", "step")} }
                            li { kbd { "Esc" } " " {text("keys", "close")} }
                        }
                    }
                },
            }
        }
    }
}

/// Moves the playhead to `frame` and picks scene `index`: the page is asked to seek, and the screen
/// follows what the page says about the scene under the playhead.
fn pick(mut selected: Signal<usize>, frame: u64, index: usize) {
    selected.set(index);
    let _ = document::eval(&format!("if (window.__seek) {{ window.__seek({frame}); }}"));
}

/// A scene's length, as seconds with one decimal.
fn seconds_label(millis: i64) -> String {
    format!("{:.1} s", millis as f64 / 1000.0)
}

/// One block of the timeline as the screen draws it.
struct Block {
    label: String,
    left: f64,
    width: f64,
    scene: Option<usize>,
    /// The frame a scene's block starts at (0 for a block that is not a scene).
    start_frame: u64,
}

/// A row of the timeline: its kind, its name, and its blocks as percentages of the whole.
fn rows_for(timeline: &Timeline, starts: &[u64]) -> Vec<(RowKind, String, Vec<Block>)> {
    let total = timeline.millis.max(1) as f64;
    timeline
        .rows
        .iter()
        .map(|row| {
            let key = match row.kind {
                RowKind::Scenes => "row_scenes",
                RowKind::Voice => "row_voice",
                RowKind::Sound => "row_sound",
                RowKind::Captions => "row_captions",
            };
            let name = text("studio", key);
            let blocks = row
                .clips
                .iter()
                .map(|c| Block {
                    label: if c.label.is_empty() {
                        name.clone()
                    } else {
                        c.label.clone()
                    },
                    left: c.start_millis as f64 / total * 100.0,
                    width: (c.millis as f64 / total * 100.0).max(0.4),
                    scene: c.scene,
                    start_frame: c.scene.and_then(|i| starts.get(i).copied()).unwrap_or(0),
                })
                .collect();
            (row.kind, name, blocks)
        })
        .collect()
}

#[component]
fn StudioScreen() -> Element {
    let opener = use_context::<Opener>();
    let mut nav = opener.nav;
    let held = opener.slot.read().clone();
    match held {
        // A one-item list, keyed by the opening: a key only rebuilds a view inside a list, and each
        // opening (another project, or the same after an edit) must start its page afresh.
        Some(opened) => rsx! {
            for o in [opened] {
                StudioOpen { key: "{o.version}", opened: o }
            }
        },
        None => rsx! {
            main { class: "page",
                h1 { {text("studio", "heading")} }
                section { class: "card empty",
                    div { class: "big", {text("studio", "empty_title")} }
                    p { {text("studio", "empty_text")} }
                    div { class: "row centred",
                        button {
                            r#type: "button",
                            class: "btn",
                            onclick: move |_| nav.set(Screen::Home),
                            {text("studio", "go_home")}
                        }
                    }
                }
            }
        },
    }
}

#[component]
fn StudioOpen(opened: Opened) -> Element {
    let api = use_context::<Arc<Api>>();
    let opener = use_context::<Opener>();
    let source = opened.source.clone();
    let measure = flag("--measure");
    let project = source.project();
    let one = Flicks::from_frames(1, project.fps).0;
    let frames = source.frames();
    let scenes = &project.sequence.scenes;
    let starts: Vec<u64> = (0..scenes.len())
        .map(|i| (project.sequence.scene_start(i).0 / one) as u64)
        .collect();
    let mut selected = use_signal(|| 0_usize);
    let mut status = use_signal(|| opened.note.clone());
    let mut making = use_signal(|| false);
    let edit_ctx = opened.dir.clone().map(|dir| EditCtx {
        api: api.clone(),
        opener: opener.clone(),
        dir,
        ids: Arc::new(scenes.iter().map(|s| s.id.as_str().to_string()).collect()),
        fps: source.fps(),
        selected,
        status,
    });

    // The timeline's blocks, as data: the page draws only those in view, at any zoom.
    let timeline = source.timeline();
    let rows = rows_for(&timeline, &starts);
    let labels: Vec<(RowKind, String)> = rows.iter().map(|(k, n, _)| (*k, n.clone())).collect();
    let rows_data: Vec<serde_json::Value> = rows
        .iter()
        .map(|(kind, _, blocks)| {
            serde_json::json!({
                "kind": kind_name(*kind),
                "clips": blocks.iter().map(|b| serde_json::json!({
                    "left": b.left,
                    "width": b.width,
                    "label": b.label,
                    "scene": if *kind == RowKind::Scenes { b.scene } else { None },
                    "start": b.start_frame,
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    let total_millis = timeline.millis;
    let config = serde_json::json!({
        "rows": rows_data,
        "total_ms": total_millis,
        "fps": source.fps(),
        "frames": frames,
        "play": text("window", "play"),
        "pause": text("window", "pause"),
        "stats": text("window", "stats"),
        "measure": measure,
        "check": [0, 100, 300, 587],
        "seconds": measure_seconds(),
        "starts": starts,
        "version": opened.version,
        "timeline_measure": timeline_clips().unwrap_or(0),
        "start_at": opened.at_frame,
        // The edit keys work only on a project with a folder (not the built-in sample).
        "edit_keys": opened.dir.is_some() && !measure,
    });
    let keys_ctx = edit_ctx.clone();
    use_effect(move || {
        // Anything the page cannot do is reported, not swallowed: in measure mode it is printed.
        let script = format!(
            "window.addEventListener('error', e => dioxus.send({{error: String(e.message)}}));\
             window.addEventListener('unhandledrejection', e => dioxus.send({{error: String(e.reason)}}));\
             try {{ ({PAGE})({config}); }} catch (e) {{ dioxus.send({{error: String(e)}}); }}"
        );
        let mut run = document::eval(&script);
        let keys_ctx = keys_ctx.clone();
        spawn(async move {
            while let Ok(seen) = run.recv::<serde_json::Value>().await {
                // The timeline measurement (E16a) prints what it found, or what went wrong, and ends.
                if timeline_clips().is_some()
                    && (seen.get("timeline").is_some() || seen.get("error").is_some())
                {
                    println!("{seen}");
                    std::process::exit(if seen.get("error").is_some() { 1 } else { 0 });
                }
                if !measure {
                    // The page says which scene the playhead is in; the panel and inspector follow.
                    if let Some(scene) = seen.get("scene").and_then(serde_json::Value::as_u64) {
                        selected.set(scene as usize);
                    }
                    // A key the person pressed for an edit.
                    if let (Some(kind), Some(ctx)) = (
                        seen.get("key")
                            .and_then(serde_json::Value::as_str)
                            .and_then(EditKind::from_key),
                        keys_ctx.clone(),
                    ) {
                        do_edit(kind, ctx);
                    }
                    continue;
                }
                println!("{seen}");
                if let Some(canvas) = seen.get("canvas").and_then(|c| c.as_object()) {
                    // The picture in the window against the program's own frame, byte for byte.
                    let reference = demo_source();
                    let mut matched = true;
                    for (number, shown) in canvas {
                        let frame = reference
                            .frame(number.parse().unwrap_or(0))
                            .expect("a frame");
                        let same = shown.as_u64() == Some(u64::from(fingerprint(&frame.rgba)));
                        println!("{{\"frame\": {number}, \"pixels_match\": {same}}}");
                        matched &= same;
                    }
                    std::process::exit(if matched { 0 } else { 3 });
                }
                if seen.get("log").is_none() {
                    std::process::exit(if seen.get("error").is_some() { 1 } else { 0 });
                }
            }
        });
        if timeline_clips().is_some() {
            // A page that never answers must not hang the measurement.
            std::thread::spawn(|| {
                std::thread::sleep(std::time::Duration::from_secs(90));
                println!("{{\"error\": \"the timeline measurement did not answer\"}}");
                std::process::exit(2);
            });
        }
        if measure {
            // A page that never answers must not hang the measurement.
            std::thread::spawn(|| {
                std::thread::sleep(std::time::Duration::from_secs(measure_seconds() + 20));
                println!("{{\"error\": \"the page did not answer\"}}");
                std::process::exit(2);
            });
        }
    });
    // Leaving the Studio stops the sound and the page's timers.
    use_drop(|| {
        let _ = document::eval("if (window.__stopPage) { window.__stopPage(); }");
    });

    let troubled = |id: &str| {
        opened
            .problems
            .iter()
            .any(|p| p.scene.as_deref() == Some(id))
    };
    let list: Vec<(usize, String, i64, u64, bool)> = scenes
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let name = if s.title.trim().is_empty() {
                text("studio", "no_title")
            } else {
                s.title.clone()
            };
            (
                i,
                name,
                s.duration.to_millis(),
                starts[i],
                troubled(s.id.as_str()),
            )
        })
        .collect();
    let at = (*selected.read()).min(scenes.len().saturating_sub(1));
    let current = scenes.get(at);
    // The selected scene's problems and the whole project's, in the program's own words.
    let here: Vec<(bool, String)> = opened
        .problems
        .iter()
        .filter(|p| match &p.scene {
            Some(id) => current.is_some_and(|s| s.id.as_str() == id),
            None => true,
        })
        .map(|p| (p.blocking, p.message.clone()))
        .collect();
    let made_word = |yes: bool| {
        if yes {
            text("studio", "made")
        } else {
            text("studio", "not_made")
        }
    };
    let facts: Vec<(String, String)> = current
        .map(|s| {
            let mut rows = vec![
                (text("studio", "f_title"), s.title.clone()),
                (
                    text("studio", "f_length"),
                    seconds_label(s.duration.to_millis()),
                ),
                (
                    text("studio", "f_says"),
                    if s.narration.trim().is_empty() {
                        text("studio", "nothing_said")
                    } else {
                        s.narration.clone()
                    },
                ),
                (text("studio", "f_look"), s.style.clone()),
                (text("studio", "f_camera"), s.camera_rig.clone()),
            ];
            if let Some(callout) = &s.callout {
                rows.push((text("studio", "f_callout"), callout.clone()));
            }
            match &s.footage {
                Some(f) => rows.push((
                    text("studio", "f_picture"),
                    text("studio", "footage_clip").replace("{file}", &f.file),
                )),
                None => {
                    rows.push((text("studio", "f_picture"), made_word(s.picture.is_some())));
                    rows.push((text("studio", "f_voice"), made_word(s.voice.is_some())));
                }
            }
            rows
        })
        .unwrap_or_default();

    let make = {
        let api = api.clone();
        let dir = opened.dir.clone();
        move |_| {
            let Some(dir) = dir.clone() else { return };
            making.set(true);
            status.set(text("studio", "making"));
            let api = api.clone();
            spawn(async move {
                let result = away(move || api.make_free_video(&dir)).await;
                making.set(false);
                match result {
                    Some(Ok(_)) => status.set(text("studio", "made_ok")),
                    Some(Err(e)) => status.set(said(&e)),
                    None => status.set(text("first_run", "checks_failed")),
                }
            });
        }
    };
    // The script file changed by hand is said, never taken in by looking: that is the person's step.
    let banner = match source.script() {
        ScriptOnDisk::Same => None,
        ScriptOnDisk::Changed => Some(text("studio", "script_changed")),
        ScriptOnDisk::Invalid(why) => Some(text("studio", "script_invalid").replace("{why}", why)),
        ScriptOnDisk::Missing => Some(text("studio", "script_missing")),
    };
    let can_take_in = *source.script() == ScriptOnDisk::Changed && opened.dir.is_some();
    let take_in = {
        let api = api.clone();
        let dir = opened.dir.clone();
        move |_| {
            let Some(dir) = dir.clone() else { return };
            let (api, opener) = (api.clone(), opener.clone());
            spawn(async move {
                let there = dir.clone();
                match away(move || api.take_in_spec(&there)).await {
                    Some(Ok(())) => opener.open(dir, move |words| status.set(words)),
                    Some(Err(e)) => status.set(said(&e)),
                    None => status.set(text("first_run", "checks_failed")),
                }
            });
        }
    };
    let title = source.title().to_string();
    let has_dir = opened.dir.is_some();
    let mut export_open = use_context::<ExportOpen>().0;
    let export_dir = opened.dir.clone();

    rsx! {
        main { class: "studio",
            h1 { class: "visually-hidden", {text("studio", "heading")} }
            if *export_open.read() && let Some(dir) = export_dir.clone() {
                ExportPanel { dir, open: export_open }
            }
            section { class: "side", "aria-label": text("studio", "panel_label"),
                div { class: "tabs",
                    button { r#type: "button", class: "tab", "aria-pressed": "true", {text("studio", "tab_scenes")} }
                    for key in ["tab_media", "tab_audio", "tab_text", "tab_effects"] {
                        div { key: "{key}", class: "tab soon", title: text("studio", "soon"), {text("studio", key)} }
                    }
                }
                ol { class: "scene-list",
                    for (i, name, millis, start, flagged) in list {
                        li { key: "{i}",
                            button {
                                r#type: "button",
                                class: "scene-item",
                                "aria-current": if at == i { "true" },
                                onclick: move |_| pick(selected, start, i),
                                span { class: "n", "{i + 1}" }
                                " "
                                span { class: "t", "{name}" }
                                " "
                                span { class: "d", "{seconds_label(millis)}" }
                                span { class: "flag",
                                    if flagged {
                                        Icon { name: "alert".to_string() }
                                        span { class: "visually-hidden", {text("studio", "needs_attention")} }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            section { class: "stage",
                div { class: "stage-bar",
                    span { class: "title", "{title}" }
                    span { class: "grow" }
                    button {
                        r#type: "button",
                        class: "btn ghost",
                        disabled: !opened.can.can_undo || edit_ctx.is_none(),
                        title: if opened.can.can_undo { text("studio", "key_undo") } else { text("studio", "editing_soon") },
                        onclick: {
                            let ctx = edit_ctx.clone();
                            move |_| if let Some(ctx) = ctx.clone() { do_edit(EditKind::Undo, ctx) }
                        },
                        {text("studio", "undo")}
                    }
                    button {
                        r#type: "button",
                        class: "btn ghost",
                        disabled: !opened.can.can_redo || edit_ctx.is_none(),
                        title: if opened.can.can_redo { text("studio", "key_redo") } else { text("studio", "editing_soon") },
                        onclick: {
                            let ctx = edit_ctx.clone();
                            move |_| if let Some(ctx) = ctx.clone() { do_edit(EditKind::Redo, ctx) }
                        },
                        {text("studio", "redo")}
                    }
                    if has_dir {
                        button { r#type: "button", class: "btn", disabled: *making.read(), onclick: make,
                            {text("studio", "make")}
                        }
                    }
                }
                if let Some(words) = banner {
                    div { class: "banner", role: "status",
                        span { "{words}" }
                        if can_take_in {
                            button { r#type: "button", class: "btn warm", onclick: take_in, {text("studio", "take_in")} }
                        }
                    }
                }
                canvas { id: "screen", role: "img", "aria-label": text("window", "screen") }
                div { class: "controls",
                    button { id: "play", class: "btn", r#type: "button" }
                    input {
                        id: "scrub",
                        r#type: "range",
                        min: "0",
                        value: "0",
                        step: "1",
                        "aria-label": text("window", "position"),
                    }
                }
                // The frame counts are for the measurements, not for the person.
                if measure {
                    div { id: "stats", class: "stats", "aria-live": "off" }
                }
                if let Some(ctx) = edit_ctx.clone() {
                    div { class: "edit-bar", role: "group", "aria-label": text("studio", "edit_label"),
                        for (kind, word, key) in [
                            (EditKind::Split, "split", Some("key_split")),
                            (EditKind::Shorter, "shorter", Some("key_shorter")),
                            (EditKind::Longer, "longer", Some("key_longer")),
                            (EditKind::Earlier, "earlier", None),
                            (EditKind::Later, "later", None),
                            (EditKind::Delete, "delete", Some("key_delete")),
                        ] {
                            button {
                                key: "{word}",
                                r#type: "button",
                                class: "btn secondary",
                                title: key.map(|k| text("studio", k)).unwrap_or_default(),
                                onclick: {
                                    let ctx = ctx.clone();
                                    move |_| do_edit(kind, ctx.clone())
                                },
                                {text("studio", word)}
                            }
                        }
                    }
                }
                div { class: "status", "aria-live": "polite", "{status}" }
            }
            aside { class: "inspector", "aria-label": text("studio", "inspector_label"),
                h2 { {text("studio", "inspector_title")} " " "{at + 1}" }
                dl { class: "facts",
                    for (name, value) in facts {
                        div { key: "{name}", class: "fact",
                            dt { "{name}" }
                            dd { "{value}" }
                        }
                    }
                }
                if !here.is_empty() {
                    div { class: "problems",
                        h3 { {text("studio", "needs_attention")} }
                        for (n, (blocking, message)) in here.into_iter().enumerate() {
                            p { key: "{n}", class: if blocking { "problem bad" } else { "problem warn" }, "{message}" }
                        }
                    }
                }
                button {
                    r#type: "button",
                    id: "open-export",
                    class: "btn",
                    disabled: !has_dir,
                    title: "⌘E",
                    onclick: move |_| export_open.set(true),
                    {text("export", "open")}
                }
                p { class: "muted note", {text("studio", "read_only")} }
            }
            section { class: "timeline", "aria-label": text("studio", "timeline_label"),
                div { class: "tl-labels",
                    div { class: "tl-ruler-label",
                        button { id: "zoom-out", r#type: "button", class: "btn ghost zoom", "aria-label": text("studio", "zoom_out"), title: "−", "−" }
                        button { id: "zoom-in", r#type: "button", class: "btn ghost zoom", "aria-label": text("studio", "zoom_in"), title: "=", "+" }
                    }
                    for (row, (kind, name)) in labels.clone().into_iter().enumerate() {
                        div { key: "{row}", class: "tl-label", "data-kind": "{kind_name(kind)}", "{name}" }
                    }
                }
                // Drawn by the page from the data above, only the blocks in view (E16a, E16c).
                div { id: "tl-scroll", class: "tl-scroll",
                    div { id: "tl-body", class: "tl-body",
                        div { id: "tl-ruler", class: "tl-ruler", "aria-hidden": "true" }
                        for (row, (kind, _)) in labels.iter().enumerate() {
                            div { key: "{row}", class: "tl-row", "data-kind": "{kind_name(*kind)}" }
                        }
                        div { id: "playhead", class: "playhead", "aria-hidden": "true" }
                    }
                }
            }
        }
    }
}

fn kind_name(kind: RowKind) -> &'static str {
    match kind {
        RowKind::Scenes => "scene",
        RowKind::Voice => "voice",
        RowKind::Sound => "sound",
        RowKind::Captions => "captions",
    }
}

/// The choices on the Generate screen, all signals, so a handler can copy them.
#[derive(Clone, Copy)]
struct GenState {
    kind: Signal<GenKind>,
    model: Signal<GenModel>,
    prompt: Signal<String>,
    shape: Signal<String>,
    voice: Signal<String>,
    status: Signal<String>,
    busy: Signal<bool>,
    /// A price waiting for the person's yes.
    confirm: Signal<Option<Micros>>,
}

impl GenState {
    fn ask(&self) -> MakeAsk {
        let kind = *self.kind.read();
        let voice = self.voice.read().trim().to_string();
        MakeAsk {
            kind,
            model: *self.model.read(),
            prompt: self.prompt.read().clone(),
            shape: (kind == GenKind::Picture).then(|| self.shape.read().clone()),
            voice: (kind == GenKind::Voice && !voice.is_empty()).then_some(voice),
        }
    }
}

fn kind_key(kind: GenKind) -> &'static str {
    match kind {
        GenKind::Picture => "picture",
        GenKind::Voice => "voice",
        GenKind::Music => "music",
    }
}

/// Makes what the screen asks for, with `approval` when the person said yes to a price.
fn start_make(
    api: Arc<Api>,
    dir: PathBuf,
    mut state: GenState,
    approval: Option<Micros>,
    mut history: Resource<Option<Result<Vec<topslate_api::Generated>, topslate_api::ApiError>>>,
    mut price: Resource<Option<Result<Micros, topslate_api::ApiError>>>,
) {
    let ask = state.ask();
    state.busy.set(true);
    state.confirm.set(None);
    state.status.set(text("generate", "making"));
    spawn(async move {
        let result = away(move || api.make_one(&dir, &ask, approval)).await;
        state.busy.set(false);
        match result {
            Some(Ok(MakeAnswer::Made(made))) => {
                state.status.set(if made.reused {
                    text("generate", "made_reused")
                } else {
                    text("generate", "made")
                });
                history.restart();
                price.restart();
            }
            // The price changed since it was shown: ask again with the new one.
            Some(Ok(MakeAnswer::NeedsYes { estimate })) => {
                state.status.set(String::new());
                state.confirm.set(Some(estimate));
            }
            Some(Err(e)) => state.status.set(said(&e)),
            None => state.status.set(text("first_run", "checks_failed")),
        }
    });
}

#[component]
fn GenerateScreen() -> Element {
    let opener = use_context::<Opener>();
    let mut nav = opener.nav;
    let held = opener.slot.read().clone();
    match held.and_then(|o| o.dir.clone().map(|dir| (dir, o))) {
        Some((dir, opened)) => {
            let shape = match opened.source.project().aspect {
                topslate_core::Aspect::Vertical => "9:16",
                topslate_core::Aspect::Landscape => "16:9",
            };
            rsx! {
                for (version, dir, title) in [(opened.version, dir, opened.source.title().to_string())] {
                    GenerateOpen {
                        key: "{version}",
                        dir,
                        shape: shape.to_string(),
                        title,
                    }
                }
            }
        }
        None => rsx! {
            main { class: "page",
                h1 { {text("generate", "heading")} }
                section { class: "card empty",
                    div { class: "big", {text("generate", "empty_title")} }
                    p { {text("generate", "empty_text")} }
                    div { class: "row centred",
                        button {
                            r#type: "button",
                            class: "btn",
                            onclick: move |_| nav.set(Screen::Home),
                            {text("generate", "go_home")}
                        }
                    }
                }
            }
        },
    }
}

#[component]
fn GenerateOpen(dir: PathBuf, shape: String, title: String) -> Element {
    let api = use_context::<Arc<Api>>();
    let made_files = use_context::<MadeFiles>();
    let state = GenState {
        kind: use_signal(|| GenKind::Picture),
        model: use_signal(|| GenModel::StandIn),
        prompt: use_signal(String::new),
        shape: use_signal(|| shape.clone()),
        voice: use_signal(String::new),
        status: use_signal(String::new),
        busy: use_signal(|| false),
        confirm: use_signal(|| None::<Micros>),
    };
    let models = use_hook({
        let api = api.clone();
        move || api.generate_models()
    });
    // Reading the Keychain can wait on a system dialog, so it is asked off the window's thread.
    let key = use_resource({
        let api = api.clone();
        move || {
            let api = api.clone();
            async move { away(move || api.key_state(KeyProvider::Gemini)).await }
        }
    });
    // The price for exactly these settings, worked out by the program a moment after typing stops.
    let price = use_resource({
        let (api, dir) = (api.clone(), dir.clone());
        move || {
            let ask = state.ask();
            let (api, dir) = (api.clone(), dir.clone());
            async move {
                if ask.prompt.trim().is_empty() {
                    return None;
                }
                tokio::time::sleep(std::time::Duration::from_millis(350)).await;
                away(move || api.make_price(&dir, &ask)).await
            }
        }
    });
    let history = use_resource({
        let (api, dir) = (api.clone(), dir.clone());
        move || {
            let (api, dir, made_files) = (api.clone(), dir.clone(), made_files.clone());
            async move {
                let list = away(move || api.history(&dir)).await;
                // Only what the history lists may be shown.
                if let (Some(Ok(items)), Ok(mut allowed)) = (&list, made_files.0.write()) {
                    *allowed = items.iter().filter_map(|i| i.file.clone()).collect();
                }
                list
            }
        }
    });

    let kind = *state.kind.read();
    let chosen = *state.model.read();
    let here: Vec<topslate_api::ModelChoice> =
        models.iter().filter(|m| m.kind == kind).cloned().collect();
    let needs_key = here.iter().any(|m| m.model == chosen && m.needs_key)
        && !matches!(&*key.read(), Some(Some(Ok(KeyState::Stored))));
    let typed = !state.prompt.read().trim().is_empty();
    let price_now: Option<Micros> = match &*price.read() {
        Some(Some(Ok(p))) => Some(*p),
        _ => None,
    };
    let price_text = if !typed {
        text("generate", "price_none")
    } else {
        match &*price.read() {
            Some(Some(Ok(p))) if *p == Micros::ZERO => text("generate", "price_free"),
            Some(Some(Ok(p))) => p.to_string(),
            Some(Some(Err(e))) => said(e),
            _ => text("generate", "price_wait"),
        }
    };
    let busy = *state.busy.read();
    let confirm = *state.confirm.read();
    let can_go = typed && !busy && !needs_key && price_now.is_some() && confirm.is_none();
    let go_label = match price_now {
        Some(p) if p > Micros::ZERO => {
            text("generate", "generate_for").replace("{price}", &p.to_string())
        }
        _ => text("generate", "generate"),
    };
    let prompt_label = text(
        "generate",
        match kind {
            GenKind::Picture => "prompt_picture",
            GenKind::Voice => "prompt_voice",
            GenKind::Music => "prompt_music",
        },
    );
    let go = {
        let (api, dir) = (api.clone(), dir.clone());
        move |_| {
            let mut state = state;
            match price_now {
                Some(p) if p > Micros::ZERO => state.confirm.set(Some(p)),
                _ => start_make(api.clone(), dir.clone(), state, None, history, price),
            }
        }
    };
    let yes = {
        let (api, dir) = (api.clone(), dir.clone());
        move |_| start_make(api.clone(), dir.clone(), state, confirm, history, price)
    };
    let items: Vec<(usize, topslate_api::Generated)> = match &*history.read() {
        Some(Some(Ok(list))) => list.iter().cloned().enumerate().collect(),
        _ => Vec::new(),
    };
    // The place of each file in the served list, which skips items whose file is gone.
    let mut served = 0_usize;
    let cards: Vec<(usize, Option<usize>, topslate_api::Generated)> = items
        .into_iter()
        .map(|(n, item)| {
            let at = item.file.as_ref().map(|_| {
                served += 1;
                served - 1
            });
            (n, at, item)
        })
        .collect();

    rsx! {
        main { class: "page generate-page",
            div { class: "page-head",
                h1 { {text("generate", "heading")} }
                span { class: "muted", {text("generate", "in_project").replace("{title}", &title)} }
            }
            div { class: "generate",
                section { class: "panel gen-models", "aria-label": text("generate", "models_label"),
                    h2 { {text("generate", "kinds_label")} }
                    div { class: "gen-kinds",
                        for k in [GenKind::Picture, GenKind::Voice, GenKind::Music] {
                            button {
                                key: "{kind_key(k)}",
                                r#type: "button",
                                class: "tab",
                                "aria-pressed": if k == kind { "true" } else { "false" },
                                onclick: move |_| {
                                    let mut s = state;
                                    s.kind.set(k);
                                    s.confirm.set(None);
                                },
                                {text("generate", kind_key(k))}
                            }
                        }
                        for soon in ["video", "lipsync", "upscale"] {
                            div { key: "{soon}", class: "tab soon", title: text("generate", "soon_framework"), {text("generate", soon)} }
                        }
                    }
                    p { class: "muted small", {text("generate", "soon_framework")} }
                    h2 { {text("generate", "models_label")} }
                    ul { class: "gen-model-list",
                        for m in here {
                            li { key: "{m.name}",
                                button {
                                    r#type: "button",
                                    class: "gen-model",
                                    "aria-pressed": if m.model == chosen { "true" } else { "false" },
                                    onclick: move |_| {
                                        let mut s = state;
                                        s.model.set(m.model);
                                        s.confirm.set(None);
                                    },
                                    span { class: "name",
                                        {if m.model == GenModel::StandIn { text("generate", "placeholder_name") } else { m.name.clone() }}
                                    }
                                    " "
                                    span { class: "sub",
                                        "{m.maker} · "
                                        {if m.free { text("generate", "free") } else { format!("{} · {}", text("generate", "priced"), text("generate", "needs_key")) }}
                                    }
                                }
                            }
                        }
                    }
                }
                section { class: "panel gen-prompt",
                    div { class: "field",
                        label { r#for: "gen-prompt", "{prompt_label}" }
                        textarea {
                            id: "gen-prompt",
                            rows: "5",
                            value: "{state.prompt}",
                            oninput: move |e| {
                                let mut s = state;
                                s.prompt.set(e.value());
                                s.confirm.set(None);
                            },
                        }
                    }
                    if kind == GenKind::Picture {
                        div { class: "field",
                            span { class: "label", {text("generate", "shape")} }
                            div { class: "segmented", role: "group", "aria-label": text("generate", "shape"),
                                for sh in ["16:9", "9:16"] {
                                    button {
                                        key: "{sh}",
                                        r#type: "button",
                                        "aria-pressed": if *state.shape.read() == sh { "true" } else { "false" },
                                        onclick: move |_| {
                                            let mut s = state;
                                            s.shape.set(sh.to_string());
                                        },
                                        "{sh}"
                                    }
                                }
                            }
                        }
                    }
                    if kind == GenKind::Voice {
                        div { class: "field",
                            label { r#for: "gen-voice", {text("generate", "voice_name")} }
                            input {
                                id: "gen-voice",
                                r#type: "text",
                                value: "{state.voice}",
                                oninput: move |e| {
                                    let mut s = state;
                                    s.voice.set(e.value());
                                },
                            }
                            p { class: "muted small", {text("generate", "voice_hint")} }
                        }
                    }
                    div { class: "field",
                        span { class: "label", {text("generate", "references")} }
                        div { class: "soon-box", {text("generate", "references_soon")} }
                    }
                }
                section { class: "panel gen-price", "aria-label": text("generate", "price"),
                    h2 { {text("generate", "price")} }
                    p { class: if typed { "price" } else { "muted" }, "aria-live": "polite", "{price_text}" }
                    if needs_key {
                        p { class: "warm-note", {text("generate", "no_key")} }
                    }
                    if let Some(p) = confirm {
                        div { class: "confirm",
                            p { {text("generate", "confirm").replace("{price}", &p.to_string())} }
                            div { class: "row",
                                button { r#type: "button", class: "btn warm", onclick: yes,
                                    {text("generate", "yes").replace("{price}", &p.to_string())}
                                }
                                button {
                                    r#type: "button",
                                    class: "btn secondary",
                                    onclick: move |_| {
                                        let mut s = state;
                                        s.confirm.set(None);
                                    },
                                    {text("generate", "cancel")}
                                }
                            }
                        }
                    } else {
                        button { r#type: "button", class: "btn gen-go", disabled: !can_go, onclick: go,
                            Icon { name: "generate".to_string() }
                            "{go_label}"
                        }
                    }
                    p { class: "status", "aria-live": "polite", "{state.status}" }
                }
            }
            section { class: "gen-history", "aria-label": text("generate", "history"),
                h2 { {text("generate", "history")} }
                if cards.is_empty() {
                    p { class: "muted", {text("generate", "history_empty")} }
                }
                div { class: "gen-grid",
                    for (n, at, item) in cards {
                        article { key: "{n}", class: "card gen-item",
                            if let Some(at) = at {
                                if item.kind == GenKind::Picture {
                                    img { src: "/made/{at}", alt: "{item.prompt}" }
                                } else {
                                    audio { controls: true, preload: "none", src: "/made/{at}", "aria-label": "{item.prompt}" }
                                }
                            }
                            div { class: "meta", {text("generate", kind_key(item.kind))} " · {item.model}" }
                            p { class: "gen-words", "{item.prompt}" }
                            div { class: "meta", {text("generate", "spent").replace("{spent}", &item.spent.to_string())} }
                            if let Some(file) = item.file.clone() {
                                button {
                                    r#type: "button",
                                    class: "btn secondary",
                                    onclick: move |_| {
                                        let _ = std::process::Command::new("open").arg("-R").arg(&file).spawn();
                                    },
                                    {text("generate", "show")}
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// What a model makes, in words.
fn capability_words(c: topslate_data::catalog::Capability) -> String {
    text("models", &format!("cap_{}", c.word()))
}

/// A price in the person's words.
fn price_words(price: &topslate_api::PriceShown) -> String {
    use topslate_api::PriceShown;
    if price.is_free() {
        return text("models", "free");
    }
    match price {
        PriceShown::PerRequest(m) => {
            text("models", "per_request").replace("{amount}", &m.to_string())
        }
        PriceShown::ByChoice { amounts, .. } => amounts
            .iter()
            .map(|(v, m)| {
                text("models", "per_choice_item")
                    .replace("{value}", v)
                    .replace("{amount}", &m.to_string())
            })
            .collect::<Vec<_>>()
            .join(" · "),
        PriceShown::PerStartedSeconds { seconds, amount } => text("models", "per_started")
            .replace("{amount}", &amount.to_string())
            .replace("{seconds}", &seconds.to_string()),
        PriceShown::PerSecond(m) => {
            text("models", "per_second").replace("{amount}", &m.to_string())
        }
        PriceShown::PerMillionTokens {
            input,
            output,
            per_call,
        } => {
            let mut words = text("models", "per_million")
                .replace("{input}", &input.to_string())
                .replace("{output}", &output.to_string());
            if *per_call > Micros::ZERO {
                words.push(' ');
                words.push_str(
                    &text("models", "per_call").replace("{amount}", &per_call.to_string()),
                );
            }
            words
        }
        PriceShown::NotPriced => text("models", "not_priced"),
    }
}

fn check_words(found: &topslate_api::ProviderCheck) -> String {
    use topslate_api::ProviderCheck;
    match found {
        ProviderCheck::Ready => text("models", "ready"),
        ProviderCheck::NoKey => text("models", "no_key"),
        ProviderCheck::KeyWorks => text("models", "key_works"),
        ProviderCheck::Problem(why) => text("models", "problem").replace("{why}", why),
        ProviderCheck::NotChecked => text("models", "not_checked"),
        ProviderCheck::Unknown => text("models", "unknown"),
    }
}

/// A job's kind in words.
fn kind_words(kind: &str) -> String {
    text("queue", &format!("kind_{kind}"))
}

fn job_state_words(state: &topslate_api::JobShown) -> String {
    use topslate_api::JobShown;
    match state {
        JobShown::Running => text("queue", "state_running"),
        JobShown::AtProvider => text("queue", "state_at_provider"),
        JobShown::Stopped => text("queue", "state_stopped"),
        JobShown::AtLimit => text("queue", "state_at_limit"),
        JobShown::Done => text("queue", "state_done"),
        JobShown::Failed(why) => text("queue", "state_failed").replace("{why}", why),
        JobShown::Cancelled => text("queue", "state_cancelled"),
    }
}

/// A spending line: what was spent of its limit, and what is left.
fn spending_words(s: &topslate_api::Spending) -> (String, String) {
    (
        text("queue", "of_limit")
            .replace("{spent}", &s.spent.to_string())
            .replace("{limit}", &s.limit.to_string()),
        text("queue", "left").replace("{left}", &s.left().to_string()),
    )
}

/// How full a spending line is, as a whole percentage for its bar.
fn spending_percent(s: &topslate_api::Spending) -> i64 {
    if s.limit.0 <= 0 {
        return 100;
    }
    (s.spent.0.saturating_mul(100) / s.limit.0).clamp(0, 100)
}

/// What the Queue screen shows: the spending and the jobs, or the sentence saying why they could
/// not be read.
type QueueRead = Result<(topslate_api::CostBoard, topslate_api::Queue), String>;

/// Today's spending and every project's, and the jobs, read off the window's thread (it asks the
/// program what is left of each unfinished run).
fn read_queue(api: &Api) -> QueueRead {
    let root = api.projects_folder();
    // No projects folder yet: today's spending, and no projects.
    if !root.exists() {
        let today = topslate_api::Spending {
            spent: api.spent_today().map_err(|e| said(&e))?,
            limit: api.caps().day,
        };
        let board = topslate_api::CostBoard {
            today,
            projects: Vec::new(),
        };
        return Ok((board, topslate_api::Queue::default()));
    }
    let board = api.cost_board(&root).map_err(|e| said(&e))?;
    let queue = api.queue(&root).map_err(|e| said(&e))?;
    Ok((board, queue))
}

/// The Queue: spending today and on each project against the limits (shown, never raised), the runs
/// that did not finish with what is left and its price (continuing needs the price typed), and every
/// job in words.
#[component]
fn QueueScreen() -> Element {
    let api = use_context::<Arc<Api>>();
    let mut typed = use_signal(HashMap::<PathBuf, String>::new);
    let mut notes = use_signal(HashMap::<PathBuf, String>::new);
    let mut busy = use_signal(|| None::<PathBuf>);
    let mut read = use_resource({
        let api = api.clone();
        move || {
            let api = api.clone();
            async move { away(move || read_queue(&api)).await }
        }
    });
    let answer = read.read().clone();
    let (board, queue) = match answer {
        Some(Some(Ok(both))) => both,
        Some(Some(Err(why))) => {
            return rsx! {
                main { class: "page",
                    h1 { {text("queue", "heading")} }
                    p { class: "problem", role: "alert", "{why}" }
                }
            };
        }
        _ => {
            return rsx! {
                main { class: "page",
                    h1 { {text("queue", "heading")} }
                    p { class: "muted", {text("queue", "loading")} }
                }
            };
        }
    };
    let (today_of, today_left) = spending_words(&board.today);
    let today_pct = spending_percent(&board.today);
    let working = busy.read().clone();

    rsx! {
        main { class: "page queue",
            div { class: "queue-head",
                h1 { {text("queue", "heading")} }
                span { class: "grow" }
                button {
                    r#type: "button",
                    class: "btn secondary",
                    disabled: working.is_some(),
                    onclick: move |_| read.restart(),
                    {text("queue", "again")}
                }
            }
            p { class: "muted", {text("queue", "intro")} }

            section { class: "panel", "aria-labelledby": "spending-h",
                h2 { id: "spending-h", {text("queue", "spending")} }
                div { class: "spend-row",
                    span { class: "spend-name", {text("queue", "today")} }
                    div { class: "bar", "aria-hidden": "true",
                        div { class: "fill", style: "width: {today_pct}%" }
                    }
                    span { "{today_of}" }
                    span { class: "muted", "{today_left}" }
                }
                for p in board.projects.iter().cloned() {
                    {
                        let (of, left) = spending_words(&p.spending);
                        let pct = spending_percent(&p.spending);
                        let after = if p.held > Micros::ZERO {
                            text("queue", "held").replace("{held}", &p.held.to_string())
                        } else {
                            left
                        };
                        rsx! {
                            div { key: "{p.dir.display()}", class: "spend-row",
                                span { class: "spend-name", "{p.title}" }
                                div { class: "bar", "aria-hidden": "true",
                                    div { class: "fill", style: "width: {pct}%" }
                                }
                                span { "{of}" }
                                span { class: "muted", "{after}" }
                            }
                        }
                    }
                }
                p { class: "muted", {text("queue", "limits_note")} }
            }

            if !queue.stopped.is_empty() {
                section { class: "panel", "aria-labelledby": "unfinished-h",
                    h2 { id: "unfinished-h", {text("queue", "unfinished")} }
                    for run in queue.stopped.iter().cloned() {
                        {
                            let dir = run.dir.clone();
                            let made = if run.made == 0 {
                                text("queue", "nothing_made")
                            } else {
                                text("queue", "made_line")
                                    .replace("{n}", &run.made.to_string())
                                    .replace("{spent}", &run.spent.to_string())
                            };
                            let left = if run.left.is_empty() {
                                text("queue", "only_video")
                            } else {
                                let list = run
                                    .left
                                    .iter()
                                    .map(|l| format!("{} × {}", l.count, kind_words(&l.what)))
                                    .collect::<Vec<_>>()
                                    .join(", ");
                                text("queue", "left_line")
                                    .replace("{list}", &list)
                                    .replace("{price}", &run.price.to_string())
                            };
                            let priced = run.price > Micros::ZERO;
                            let label = text("queue", "amount_label")
                                .replace("{price}", &run.price.to_string());
                            let value = typed.read().get(&dir).cloned().unwrap_or_default();
                            let note = notes.read().get(&dir).cloned();
                            let this_busy = working.as_ref() == Some(&dir);
                            let api = api.clone();
                            let for_input = dir.clone();
                            rsx! {
                                article { key: "{dir.display()}", class: "unfinished", "aria-label": "{run.project}",
                                    h3 { "{run.project}" }
                                    p { "{made}" }
                                    p { "{left}" }
                                    form {
                                        class: "continue",
                                        onsubmit: move |e| {
                                            e.prevent_default();
                                            let dir = dir.clone();
                                            let amount = typed.read().get(&dir).cloned().unwrap_or_default();
                                            busy.set(Some(dir.clone()));
                                            notes.write().insert(dir.clone(), text("queue", "continuing"));
                                            let api = api.clone();
                                            spawn(async move {
                                                let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
                                                let there = dir.clone();
                                                let work = away(move || {
                                                    api.continue_run(&there, &amount, |p| {
                                                        let _ = tx.send(p);
                                                    })
                                                });
                                                tokio::pin!(work);
                                                let result = loop {
                                                    tokio::select! {
                                                        Some(p) = rx.recv() => { notes.write().insert(dir.clone(), progress_words(p)); }
                                                        done = &mut work => break done,
                                                    }
                                                };
                                                busy.set(None);
                                                let words = match result {
                                                    Some(Ok(video)) if video.spent > Micros::ZERO => text("queue", "continued_paid")
                                                        .replace("{price}", &video.spent.to_string()),
                                                    Some(Ok(_)) => text("queue", "continued"),
                                                    Some(Err(e)) => said(&e),
                                                    None => text("first_run", "checks_failed"),
                                                };
                                                notes.write().insert(dir.clone(), words);
                                                read.restart();
                                            });
                                        },
                                        if priced {
                                            label { class: "amount",
                                                span { "{label}" }
                                                input {
                                                    r#type: "text",
                                                    inputmode: "decimal",
                                                    autocomplete: "off",
                                                    value: "{value}",
                                                    oninput: move |e| {
                                                        typed.write().insert(for_input.clone(), e.value());
                                                    },
                                                }
                                            }
                                        }
                                        button {
                                            r#type: "submit",
                                            class: "btn",
                                            disabled: working.is_some(),
                                            if priced {
                                                {text("queue", "continue")}
                                            } else {
                                                {text("queue", "continue_free")}
                                            }
                                        }
                                    }
                                    if let Some(n) = note {
                                        p { class: if this_busy { "muted" } else { "note" }, role: "status", "{n}" }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            section { class: "panel", "aria-labelledby": "jobs-h",
                h2 { id: "jobs-h", {text("queue", "jobs")} }
                if queue.items.is_empty() {
                    p { class: "muted", {text("queue", "no_jobs")} }
                } else {
                    table { class: "jobs",
                        thead {
                            tr {
                                th { scope: "col", {text("queue", "what")} }
                                th { scope: "col", {text("queue", "project")} }
                                th { scope: "col", {text("queue", "model")} }
                                th { scope: "col", {text("queue", "money")} }
                                th { scope: "col", {text("queue", "state")} }
                            }
                        }
                        tbody {
                            for (n, item) in queue.items.iter().enumerate() {
                                tr { key: "{n}", class: if item.state.is_open() { "open" } else { "" },
                                    td { {kind_words(&item.what)} }
                                    td { "{item.project}" }
                                    td { "{item.model}" }
                                    td {
                                        {match item.cost {
                                            Some(c) => text("queue", "cost").replace("{amount}", &c.to_string()),
                                            None => text("queue", "price").replace("{amount}", &item.price.to_string()),
                                        }}
                                    }
                                    td { {job_state_words(&item.state)} }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn ModelsScreen() -> Element {
    use topslate_data::catalog::Capability;
    let api = use_context::<Arc<Api>>();
    let mut filter = use_signal(|| None::<Capability>);
    let mut found = use_signal(HashMap::<String, String>::new);
    // Whether a key is kept is read from the Keychain, which can wait on a system dialog, so the
    // list is made off the window's thread.
    let providers = use_resource({
        let api = api.clone();
        move || {
            let api = api.clone();
            async move { away(move || api.models()).await.unwrap_or_default() }
        }
    });
    let list = providers.read().clone();
    let Some(list) = list else {
        return rsx! {
            main { class: "page",
                h1 { {text("models", "heading")} }
                p { class: "muted", {text("models", "loading")} }
            }
        };
    };
    // Only the kinds some model makes are offered as filters.
    let present: Vec<Capability> = Capability::ALL
        .into_iter()
        .filter(|c| {
            list.iter()
                .any(|p| p.models.iter().any(|m| m.makes.contains(c)))
        })
        .collect();
    let chosen = *filter.read();
    let shown: Vec<topslate_api::ProviderShown> = list
        .into_iter()
        .map(|mut p| {
            if let Some(c) = chosen {
                p.models.retain(|m| m.makes.contains(&c));
            }
            p
        })
        .filter(|p| !p.models.is_empty())
        .collect();

    rsx! {
        main { class: "page",
            h1 { {text("models", "heading")} }
            p { class: "muted", {text("models", "intro")} }
            div { class: "model-filters", role: "group", "aria-label": text("models", "filter_label"),
                button {
                    r#type: "button",
                    class: "tab",
                    "aria-pressed": if chosen.is_none() { "true" } else { "false" },
                    onclick: move |_| filter.set(None),
                    {text("models", "all")}
                }
                for c in present {
                    button {
                        key: "{c.word()}",
                        r#type: "button",
                        class: "tab",
                        "aria-pressed": if chosen == Some(c) { "true" } else { "false" },
                        onclick: move |_| filter.set(Some(c)),
                        {capability_words(c)}
                    }
                }
            }
            if shown.is_empty() {
                p { class: "muted", {text("models", "none")} }
            }
            for p in shown {
                section { key: "{p.id}", class: "panel provider-card", "aria-label": "{p.name}",
                    div { class: "provider-head",
                        h2 { "{p.name}" }
                        span { class: "chip",
                            {match p.key {
                                topslate_api::KeyNeed::NoKey => text("models", "key_none"),
                                topslate_api::KeyNeed::NeedsKey { kept: true } => text("models", "key_kept"),
                                topslate_api::KeyNeed::NeedsKey { kept: false } => text("models", "key_missing"),
                            }}
                        }
                        span { class: "grow" }
                        button {
                            r#type: "button",
                            class: "btn secondary",
                            "aria-label": format!("{} {}", text("models", "check"), p.name),
                            onclick: {
                                let (api, id) = (api.clone(), p.id.clone());
                                move |_| {
                                    let (api, id) = (api.clone(), id.clone());
                                    found.write().insert(id.clone(), text("models", "checking"));
                                    spawn(async move {
                                        let there = id.clone();
                                        let answer = away(move || api.check_provider(&there)).await;
                                        let words = answer
                                            .map(|a| check_words(&a))
                                            .unwrap_or_else(|| text("models", "unknown"));
                                        found.write().insert(id, words);
                                    });
                                }
                            },
                            {text("models", "check")}
                        }
                    }
                    if let Some(words) = found.read().get(&p.id).cloned() {
                        p { class: "status", role: "status", "{words}" }
                    }
                    ul { class: "model-list",
                        for m in p.models {
                            li { key: "{m.id}", class: "model-row",
                                span { class: "name",
                                    "{m.name}"
                                    if m.slow {
                                        span { class: "tag", {text("models", "slow")} }
                                    }
                                }
                                span { class: "makes",
                                    {m.makes.iter().map(|c| capability_words(*c)).collect::<Vec<_>>().join(", ")}
                                }
                                span { class: "price", {price_words(&m.price)} }
                                span { class: "read",
                                    {text("models", "read_on").replace("{date}", &m.read_on).replace("{source}", &m.source)}
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
