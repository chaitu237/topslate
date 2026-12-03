//! The one door the desktop app uses.
//!
//! The interface holds no state of its own. It asks this crate, and this crate asks the program:
//! a command is run by the real `topslate` program (so a change made on a screen is exactly the change
//! the command line would make), after the same policy function that decides for the command line
//! and the agent server. What it returns is data, never a screen.
//!
//! Two rules hold here and are tested:
//! * only commands in the program's own list can be run, and nothing else;
//! * the door never approves a spend on its own. A command that would cost money stops and says
//!   what it would cost, and runs only when the caller passes an amount that covers it.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;

use serde_json::Value;
use topslate_core::Micros;
use topslate_jobs::Caps;
use topslate_policy::{
    Action, Actor, Context, Decision, Effects, Level, Publishing, Room, Spend, decide, declared,
    declared_commands, describe_effects,
};
use topslate_secrets::{KeychainStore, Secret, SecretStore};
use topslate_store::{ProjectStore, SpecStatus, StoreError};

/// How much of a command's error output is kept when it fails without a message of its own.
const STDERR_KEPT: usize = 2000;

/// Commands that need a terminal, or are servers: the app does these another way.
const TERMINAL_ONLY: [&str; 6] = [
    "chat",
    "mcp",
    "key set",
    "sidecar parler",
    "sidecar stand-in",
    "sidecar whisper",
];

/// The ending of a project folder's name (`brand.toml`).
const PROJECT_EXTENSION: &str = topslate_brand::PROJECT_EXTENSION;

mod export;
mod queue;
pub use export::{ExportCheck, ExportChoice, Exported};
pub use queue::{
    CostBoard, JobShown, LeftToMake, ProjectSpending, Queue, QueueItem, Spending, StoppedRun,
};

/// The most characters a folder name made from an idea has.
const SLUG_MAX: usize = 40;

/// A character a folder name keeps: a Latin letter or digit, or a Devanagari letter, vowel sign or
/// digit (Hindi and Marathi), but not the danda that ends a sentence.
fn word_char(c: char) -> bool {
    c.is_ascii_alphanumeric()
        || (('\u{0900}'..='\u{097F}').contains(&c) && !matches!(c, '\u{0964}' | '\u{0965}'))
}

/// The folder name an idea gets: its words, Latin letters in lower case, joined by dashes, at most
/// 40 characters and cut between words. An idea with none of those letters is called `project`.
fn slug(idea: &str) -> String {
    let mut out: Vec<char> = Vec::new();
    for c in idea.chars() {
        if word_char(c) {
            out.push(c.to_ascii_lowercase());
        } else if out.last().is_some_and(|l| *l != '-') {
            out.push('-');
        }
    }
    while out.last() == Some(&'-') {
        out.pop();
    }
    if out.len() > SLUG_MAX {
        // Cut at the last dash that leaves at most the limit; one word longer than that has nowhere
        // kinder to be cut.
        let cut = out[..=SLUG_MAX]
            .iter()
            .rposition(|c| *c == '-')
            .filter(|at| *at > 0)
            .unwrap_or(SLUG_MAX);
        out.truncate(cut);
    }
    if out.is_empty() {
        "project".to_string()
    } else {
        out.into_iter().collect()
    }
}

/// Base 64, the way a data address spells bytes.
fn base64(bytes: &[u8]) -> String {
    const SET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0_u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(SET[(n >> (18 - 6 * i) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::base64;

    #[test]
    fn a_folder_name_is_cut_between_words_not_in_the_middle_of_one() {
        let long = "A tea stall at dawn: how a small shop holds a neighbourhood together";
        let name = super::slug(long);
        assert_eq!(name, "a-tea-stall-at-dawn-how-a-small-shop");
        assert!(name.len() <= 40);
        assert_eq!(super::slug("Chai"), "chai");
        assert_eq!(super::slug("  --Hello,   World!--  "), "hello-world");
        // Hindi and Marathi keep their own letters, vowel signs included.
        assert_eq!(super::slug("सुबह की चाय।"), "सुबह-की-चाय");
        assert_eq!(super::slug("माझी शाळा"), "माझी-शाळा");
        assert_eq!(super::slug("!!!"), "project");
        // One word longer than the limit is cut, since there is nowhere kinder to cut it.
        assert_eq!(super::slug(&"x".repeat(60)).len(), 40);
    }

    #[test]
    fn base64_matches_the_standard_examples() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"M"), "TQ==");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Many hands"), "TWFueSBoYW5kcw==");
        assert_eq!(base64(&[0, 255, 254, 253]), "AP/+/Q==");
    }
}

/// The export preset of the free videos (`data/home.toml`).
fn free_preset() -> Result<String, ApiError> {
    topslate_data::load()
        .map(|d| d.home.free_video_preset)
        .map_err(|e| ApiError::Store(e.to_string()))
}

/// The newest finished video in a project's `renders` folder (a failed-checks file is not one).
fn latest_video(renders: &Path) -> Option<PathBuf> {
    std::fs::read_dir(renders)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension().is_some_and(|x| x == "mp4")
                && !p.to_string_lossy().contains("failed-checks")
        })
        .max_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok())
}

/// Commands whose first word takes arguments before the second: `topslate edit PROJECT trim ...`.
/// The caller gives the arguments in reading order (`PROJECT`, then the rest); the first `n` go
/// between the words. Every other command is its words, then its arguments.
const BETWEEN_WORDS: [(&str, usize); 1] = [("edit", 1)];

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("`{0}` is not a command of this program.")]
    NoSuchCommand(String),
    #[error("`{0}` needs a terminal, so the app does it another way.")]
    NeedsTerminal(String),
    #[error("{reason}")]
    Refused { rule: &'static str, reason: String },
    #[error("`{}` is not a project folder.", .0.display())]
    NotAProject(PathBuf),
    #[error("The topslate program could not be started: {0}")]
    CouldNotStart(String),
    #[error("{0}")]
    Store(String),
    /// What was typed cannot be a key. The sentence never repeats what was typed.
    #[error("{0}")]
    BadKey(String),
    /// What was typed cannot start a project.
    #[error("{0}")]
    BadIdea(IdeaProblem),
    /// The edit was not made, in the program's words (it says why).
    #[error("{0}")]
    EditRefused(String),
    /// The amount typed to approve a price is missing, not an amount, or does not cover it; the
    /// sentence names the price.
    #[error("{0}")]
    Amount(String),
}

/// One command the program has, with what it does.
#[derive(Debug, Clone, PartialEq)]
pub struct CommandInfo {
    /// How it is typed, for example `edit trim`.
    pub name: String,
    /// What it does, in words.
    pub effects: String,
    pub writes: bool,
    /// It may cost money; the price is shown first and nothing is spent without a yes.
    pub spends: bool,
    /// Needs a terminal or is a server: `run` refuses it.
    pub terminal_only: bool,
}

/// What a command did.
#[derive(Debug, Clone, PartialEq)]
pub enum Answer {
    /// It finished; its own JSON.
    Done(Value),
    /// It would spend money nobody approved, and did nothing. `estimate` is the price.
    NeedsYes { estimate: Micros, message: String },
    /// It ran and did not finish; `message` is a sentence for the person.
    Failed { code: String, message: String },
}

/// Whether the spec file agrees with the project.
#[derive(Debug, Clone, PartialEq)]
pub enum SpecState {
    InSync,
    /// Someone changed the file (a person's hand edit, an agent). Nothing is applied until asked.
    ChangedOnDisk,
    /// The file cannot be read as a spec; the text says why.
    Invalid(String),
    Missing,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneView {
    pub id: String,
    pub title: String,
    pub millis: i64,
    /// The video's name when the scene is a clip of the person's own footage.
    pub footage: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Problem {
    pub blocking: bool,
    pub message: String,
    /// The scene it is in (`scene_02`), when it is in one.
    pub scene: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProjectView {
    pub title: String,
    pub scenes: Vec<SceneView>,
    pub spec: SpecState,
    pub problems: Vec<Problem>,
}

/// Disk, in bytes.
#[derive(Debug, Clone, PartialEq)]
pub struct DiskView {
    /// Free on the disk the project is on.
    pub free_bytes: u64,
    /// Everything in the project folder.
    pub project_bytes: u64,
    /// The part of it that can be made again.
    pub cache_bytes: u64,
}

/// A service a key is kept for.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum KeyProvider {
    Gemini,
    Anthropic,
}

impl KeyProvider {
    /// The name the service goes by in words.
    pub fn label(self) -> &'static str {
        match self {
            KeyProvider::Gemini => "Gemini",
            KeyProvider::Anthropic => "Anthropic",
        }
    }
}

/// Whether a key is kept. The key itself is never handed back.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum KeyState {
    Stored,
    NotStored,
}

/// One thing the program checks about itself, in words.
#[derive(Debug, Clone, PartialEq)]
pub struct HealthCheck {
    /// `data_files`, `fonts`, `media_helper`, `models`, or `sidecar:<name>`.
    pub id: String,
    pub ok: bool,
    pub detail: String,
}

/// What the program checks about itself. It says nothing about keys: that is a separate question
/// (`key_state`), because answering it can wait on the Keychain's own permission dialog, and the
/// health checks must never wait on that.
#[derive(Debug, Clone, PartialEq)]
pub struct Health {
    pub checks: Vec<HealthCheck>,
}

/// Why what was typed cannot start a project. The window says it in the person's language
/// (`data/ui/en.toml`, group `home`); the words here are for logs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum IdeaProblem {
    #[error("the idea is empty")]
    Empty,
    #[error("the idea is longer than {max} characters")]
    TooLong { max: usize },
}

/// The most characters an idea may have.
pub const IDEA_MAX: usize = 2_000;

/// What the Generate screen can make today. Video, lip sync and upscaling come with the provider
/// framework (E12).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GenKind {
    Picture,
    Voice,
    Music,
}

impl GenKind {
    /// The word `topslate make` takes.
    fn word(self) -> &'static str {
        match self {
            GenKind::Picture => "picture",
            GenKind::Voice => "voice",
            GenKind::Music => "music",
        }
    }

    fn from_job(kind: &str) -> Option<GenKind> {
        match kind {
            "image" => Some(GenKind::Picture),
            "speech" => Some(GenKind::Voice),
            "music" => Some(GenKind::Music),
            _ => None,
        }
    }
}

/// Who makes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GenModel {
    /// The free placeholders: made on this Mac, nothing sent, no cost.
    StandIn,
    /// The placeholders with the provider's real prices, still calling nothing: to try the price
    /// and the yes without spending.
    PricedStandIn,
    /// The provider's own model (`data/providers/gemini.toml`): priced, needs a key.
    Provider,
}

/// One model the screen can offer.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelChoice {
    pub kind: GenKind,
    pub model: GenModel,
    /// The model's name: from the data file for a provider's model.
    pub name: String,
    pub maker: String,
    pub free: bool,
    pub needs_key: bool,
}

/// One thing to make.
#[derive(Debug, Clone, PartialEq)]
pub struct MakeAsk {
    pub kind: GenKind,
    pub model: GenModel,
    /// The picture or music described, or the words the voice says.
    pub prompt: String,
    /// `16:9` or `9:16`; the project's shape when not given.
    pub shape: Option<String>,
    pub voice: Option<String>,
}

/// What was made.
#[derive(Debug, Clone, PartialEq)]
pub struct Made {
    pub kind: GenKind,
    pub file: PathBuf,
    pub spent: Micros,
    pub reused: bool,
}

/// The answer to a make.
#[derive(Debug, Clone, PartialEq)]
pub enum MakeAnswer {
    Made(Made),
    /// It costs this much; nothing was made. Ask the person, then make again with their yes.
    NeedsYes {
        estimate: Micros,
    },
}

/// One thing in a project's history.
#[derive(Debug, Clone, PartialEq)]
pub struct Generated {
    pub kind: GenKind,
    /// The words it was made from (a scene's picture shows its whole prompt).
    pub prompt: String,
    pub model: String,
    pub spent: Micros,
    /// The file, when it is still in the project.
    pub file: Option<PathBuf>,
    /// When it was asked for, in milliseconds since 1970.
    pub when_ms: i64,
}

/// Whether a provider needs a key, and whether one is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyNeed {
    NoKey,
    NeedsKey { kept: bool },
}

/// A model's price, for the screen to say in the person's words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PriceShown {
    PerRequest(Micros),
    ByChoice {
        control: String,
        amounts: Vec<(String, Micros)>,
    },
    PerStartedSeconds {
        seconds: u32,
        amount: Micros,
    },
    PerSecond(Micros),
    PerMillionTokens {
        input: Micros,
        output: Micros,
        per_call: Micros,
    },
    NotPriced,
}

impl PriceShown {
    /// Nothing is ever charged.
    pub fn is_free(&self) -> bool {
        match self {
            PriceShown::PerRequest(m) | PriceShown::PerSecond(m) => *m == Micros::ZERO,
            PriceShown::PerStartedSeconds { amount, .. } => *amount == Micros::ZERO,
            PriceShown::ByChoice { amounts, .. } => amounts.iter().all(|(_, m)| *m == Micros::ZERO),
            PriceShown::PerMillionTokens {
                input,
                output,
                per_call,
            } => *input == Micros::ZERO && *output == Micros::ZERO && *per_call == Micros::ZERO,
            PriceShown::NotPriced => false,
        }
    }

    fn of(rule: &topslate_data::catalog::PriceRule) -> PriceShown {
        use topslate_data::catalog::PriceRule;
        match rule {
            PriceRule::PerRequest { amount } => PriceShown::PerRequest(*amount),
            PriceRule::PerChoice { control, amounts } => PriceShown::ByChoice {
                control: control.clone(),
                amounts: amounts.iter().map(|(k, v)| (k.clone(), *v)).collect(),
            },
            PriceRule::PerStartedBlock { seconds, amount } => PriceShown::PerStartedSeconds {
                seconds: *seconds,
                amount: *amount,
            },
            PriceRule::PerSecond { amount } => PriceShown::PerSecond(*amount),
            PriceRule::PerMillionTokens {
                input,
                output,
                per_request,
            } => PriceShown::PerMillionTokens {
                input: *input,
                output: *output,
                per_call: *per_request,
            },
            PriceRule::NotPriced => PriceShown::NotPriced,
        }
    }
}

/// One model, as the Models screen shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelShown {
    pub id: String,
    pub name: String,
    pub makes: Vec<topslate_data::catalog::Capability>,
    /// Started at the provider and waited for (video and the like), not answered at once.
    pub slow: bool,
    pub price: PriceShown,
    /// When the price was read, and the page (or file) it was read from.
    pub read_on: String,
    pub source: String,
}

/// One provider, as the Models screen shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderShown {
    pub id: String,
    pub name: String,
    pub key: KeyNeed,
    pub models: Vec<ModelShown>,
}

/// What a provider check found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProviderCheck {
    /// Works with nothing more: the placeholders, a service on this computer.
    Ready,
    NoKey,
    /// The key was accepted and the provider answered.
    KeyWorks,
    /// The provider said no, or could not be reached; the program's words.
    Problem(String),
    /// The program cannot check this provider yet.
    NotChecked,
    Unknown,
}

/// One project as the Home screen shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectCard {
    pub dir: PathBuf,
    pub title: String,
    pub scenes: usize,
    pub millis: i64,
    /// Seconds since 1970 of the last change to the script or the project.
    pub modified_secs: u64,
    /// Some picture, voice or video of the person's is in it, so the Studio has something to show.
    pub made: bool,
    /// A finished video exists.
    pub rendered: bool,
    /// The newest finished video.
    pub video: Option<PathBuf>,
    /// A picture made from the latest finished video, kept in the project's cache.
    pub thumbnail: Option<PathBuf>,
    /// Why the project could not be read, in a sentence, when it could not.
    pub problem: Option<String>,
}

/// A project made from an idea.
#[derive(Debug, Clone, PartialEq)]
pub struct Created {
    pub dir: PathBuf,
    /// The person's own words, shortened: what the screen says, not the folder's name.
    pub title: String,
    pub spent: Micros,
}

/// The first video, made with no key and no cost.
#[derive(Debug, Clone, PartialEq)]
pub struct FirstVideo {
    pub video: PathBuf,
    /// Every output check passed.
    pub passed: bool,
    pub spent: Micros,
}

/// One edit in the Studio. Times are in frames of the project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditOp {
    /// Cuts the scene playing at this frame in two.
    Split {
        at_frame: i64,
    },
    /// Moves a scene's end (or, with `head`, its start) by this many frames; later scenes move too.
    Trim {
        scene: String,
        by_frames: i64,
        head: bool,
    },
    /// Moves the cut after a scene; the video keeps its length.
    Roll {
        scene: String,
        by_frames: i64,
    },
    Delete {
        scene: String,
    },
    /// To a place in the order, counting from 1.
    Move {
        scene: String,
        to: usize,
    },
}

/// What can be done after an edit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EditDone {
    pub can_undo: bool,
    pub can_redo: bool,
}

/// A new project's shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Shape {
    /// 16:9, wide.
    #[default]
    Landscape,
    /// 9:16, tall, for phones.
    Vertical,
}

/// What Home asks when a project is made from an idea.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CreateChoices {
    pub shape: Shape,
}

/// The answer to a step that may cost money.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepAnswer {
    Done {
        spent: Micros,
    },
    /// It costs this much; nothing was done. Ask the person, then run it again with their yes.
    NeedsYes {
        estimate: Micros,
    },
}

/// How the video is made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoChoices {
    /// What makes the pictures, voices and music.
    pub maker: GenModel,
    /// The voice's language (`en`, `hi`, `mr`); the project's last choice when not given.
    pub language: Option<String>,
    /// The voice's name; the project's last choice when not given.
    pub voice: Option<String>,
}

/// The answer to making a video.
#[derive(Debug, Clone, PartialEq)]
pub enum VideoAnswer {
    Made(FirstVideo),
    NeedsYes { estimate: Micros },
}

/// What the program says while a video is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    /// Pictures, voices, music and the rest made (or found made before) so far.
    Made { count: u32 },
    /// Frames of the video written so far, of all.
    Rendering { done: u64, total: u64 },
}

/// Reads one progress line of the program (`job done ($0.00)`, `render draft-360 24/143`).
fn progress_of(line: &str, made: &mut u32) -> Option<Progress> {
    let line = line.trim();
    if line.starts_with("job done") || line.starts_with("job reused") {
        *made += 1;
        return Some(Progress::Made { count: *made });
    }
    let mut words = line.split_whitespace();
    if words.next() == Some("render") {
        let (done, total) = words.nth(1)?.split_once('/')?;
        return Some(Progress::Rendering {
            done: done.parse().ok()?,
            total: total.parse().ok()?,
        });
    }
    None
}

/// What a video run did, with the program's own sentence when it stopped for a price or a limit.
enum VideoRun {
    Made(FirstVideo),
    NeedsYes { estimate: Micros, message: String },
}

/// What may be spent, in all, for one project and for one day. Shown; the door never raises them.
#[derive(Debug, Clone, PartialEq)]
pub struct CapsView {
    pub project: Micros,
    pub day: Micros,
}

/// The sample script the first video is made from.
const FIRST_SCRIPT: &str = include_str!("../../../spec/examples/minimal.video.spec.md");

/// Flags that change what may be spent. A person does that on the command line, not through a screen.
const LIMIT_FLAGS: [&str; 2] = ["--project-cap", "--day-cap"];

pub struct Api {
    exe: PathBuf,
    env: Vec<(String, String)>,
    secrets: Option<Arc<dyn SecretStore>>,
    /// Where the app keeps its own small files. Default: `~/Library/Application Support/TopSlate/app`.
    data_dir: Option<PathBuf>,
    /// The day's spending file the program writes. Default: the program's own.
    ledger_file: Option<PathBuf>,
    /// Where projects go. Default: `~/Movies/<the product's name>`.
    projects_folder: Option<PathBuf>,
}

impl std::fmt::Debug for Api {
    /// Says nothing about keys, whatever they hold.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Api({})", self.exe.display())
    }
}

impl Api {
    /// `exe` is the `topslate` program.
    pub fn new(exe: PathBuf) -> Api {
        Api {
            exe,
            env: Vec::new(),
            secrets: None,
            data_dir: None,
            ledger_file: None,
            projects_folder: None,
        }
    }

    /// Where the day's spending is read from (tests use their own file).
    pub fn with_ledger_file(mut self, file: PathBuf) -> Api {
        self.ledger_file = Some(file);
        self
    }

    fn ledger_file(&self) -> PathBuf {
        self.ledger_file
            .clone()
            .unwrap_or_else(topslate_jobs::FileLedger::default_path)
    }

    /// Where the app keeps its own small files (whether the first run happened).
    pub fn with_data_dir(mut self, dir: PathBuf) -> Api {
        self.data_dir = Some(dir);
        self
    }

    fn data_dir(&self) -> PathBuf {
        self.data_dir.clone().unwrap_or_else(|| {
            let home = std::env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_default();
            home.join("Library/Application Support/TopSlate/app")
        })
    }

    /// Whether to show the welcome that asks for a key. It is asked for once: not when the first run
    /// is over (a key added, or the free video tried), and not when a key is already kept (a new app
    /// folder, a reinstall), in which case the note that it happened is made here.
    pub fn needs_welcome(&self) -> bool {
        if self.first_run_done() {
            return false;
        }
        if matches!(self.key_state(KeyProvider::Gemini), Ok(KeyState::Stored)) {
            let _ = self.mark_first_run_done();
            return false;
        }
        true
    }

    /// Whether the first-run screen has been done with. Kept in a file, so it survives the app.
    pub fn first_run_done(&self) -> bool {
        self.data_dir().join("first-run-done").is_file()
    }

    /// Notes that the first run is over, whether a key was added or the free video was tried.
    pub fn mark_first_run_done(&self) -> Result<(), ApiError> {
        let dir = self.data_dir();
        std::fs::create_dir_all(&dir)
            .map_err(|e| ApiError::Store(format!("The app's folder could not be made: {e}.")))?;
        let marker = dir.join("first-run-done");
        let partial = dir.join(".first-run-done.partial");
        std::fs::write(&partial, b"done\n")
            .and_then(|()| std::fs::rename(&partial, &marker))
            .map_err(|e| ApiError::Store(format!("The first run could not be noted: {e}.")))
    }

    /// Where keys are kept. Without this they are in the macOS Keychain, unless
    /// `TOPSLATE_KEYCHAIN=off` was given to the program, which means nowhere.
    pub fn with_secrets(mut self, store: Arc<dyn SecretStore>) -> Api {
        self.secrets = Some(store);
        self
    }

    /// Sets an environment variable for the program the door starts (where the media helper is, for
    /// example). The door never reads it itself.
    pub fn with_env(mut self, key: &str, value: &str) -> Api {
        self.env.push((key.to_string(), value.to_string()));
        self
    }

    /// Every command of the program, by the name it is typed with.
    pub fn commands(&self) -> Vec<CommandInfo> {
        let mut found: Vec<CommandInfo> = declared_commands()
            .into_iter()
            .filter_map(|name| {
                let effects = declared(name)?;
                Some(CommandInfo {
                    name: name.to_string(),
                    effects: describe_effects(&effects),
                    writes: effects.writes,
                    spends: effects.spend != Spend::None,
                    terminal_only: TERMINAL_ONLY.contains(&name),
                })
            })
            .collect();
        found.sort_by(|a, b| a.name.cmp(&b.name));
        found
    }

    /// Runs one command. `command` is its typed name (`edit trim`) and must be in the program's
    /// own list; `args` are its arguments. `approval` is an amount a person said yes to: it is
    /// passed to a command that may spend, and only then. Without it a command that would spend
    /// stops and answers with the price.
    pub fn run(
        &self,
        command: &str,
        args: &[String],
        approval: Option<Micros>,
    ) -> Result<Answer, ApiError> {
        self.run_watched(command, args, approval, &mut |_| {})
    }

    /// Like [`run`](Self::run), telling `on_line` each line the program says about its progress, as
    /// it says it.
    pub fn run_watched(
        &self,
        command: &str,
        args: &[String],
        approval: Option<Micros>,
        on_line: &mut dyn FnMut(&str),
    ) -> Result<Answer, ApiError> {
        let Some(effects) = declared(command) else {
            return Err(ApiError::NoSuchCommand(command.to_string()));
        };
        if TERMINAL_ONLY.contains(&command) {
            return Err(ApiError::NeedsTerminal(command.to_string()));
        }
        // The same function that decides for the command line and the agent server. The price is
        // the command's own gate to check (it knows the estimate), so what is decided here is
        // everything else about the action.
        let action = Action {
            name: command.to_string(),
            actor: Actor::Person,
            effects: Some(Effects {
                spend: Spend::None,
                ..effects.clone()
            }),
        };
        match decide(&person_context(), &action) {
            Decision::Allow => {}
            Decision::Ask { reason, rule, .. } | Decision::Refuse { reason, rule } => {
                return Err(ApiError::Refused { rule, reason });
            }
        }
        if let Some(flag) = args.iter().find(|a| LIMIT_FLAGS.contains(&a.as_str())) {
            return Err(ApiError::Refused {
                rule: "limits-are-the-persons",
                reason: format!(
                    "`{flag}` would change what may be spent; only the person does that, on the command line."
                ),
            });
        }
        let mut argv: Vec<String> = vec!["--json".into()];
        let mut words = command.split(' ');
        let first = words.next().unwrap_or_default();
        argv.push(first.to_string());
        let between = BETWEEN_WORDS
            .iter()
            .find_map(|(name, n)| (*name == first).then_some(*n))
            .unwrap_or(0)
            .min(args.len());
        argv.extend(args[..between].iter().cloned());
        argv.extend(words.map(str::to_string));
        argv.extend(args[between..].iter().cloned());
        if let (Some(amount), true) = (approval, effects.spend != Spend::None) {
            argv.push("--approve".into());
            // Four decimals, rounded up, so the amount always covers what it was meant to.
            let tenths = (amount.0 + 99) / 100;
            argv.push(format!("{}.{:04}", tenths / 10_000, tenths % 10_000));
        }
        self.start(&argv, on_line)
    }

    /// The spending limits, shown. They are the program's own (a project and a day).
    pub fn caps(&self) -> CapsView {
        let caps = Caps::default();
        CapsView {
            project: caps.project,
            day: caps.day,
        }
    }

    /// `TOPSLATE_KEYCHAIN=off`, given to the door or set for the app itself, as the command line reads
    /// it: the Keychain is never touched.
    fn keychain_off(&self) -> bool {
        self.env
            .iter()
            .any(|(k, v)| k == "TOPSLATE_KEYCHAIN" && v == "off")
            || std::env::var("TOPSLATE_KEYCHAIN").is_ok_and(|v| v == "off")
    }

    /// Where a service's key is kept, by the name the Keychain knows it by.
    fn key_name(provider: KeyProvider) -> String {
        match provider {
            KeyProvider::Gemini => topslate_providers::gemini::KEY_NAME.to_string(),
            KeyProvider::Anthropic => topslate_data::load()
                .map(|d| d.anthropic.key_name)
                .unwrap_or_else(|_| "anthropic_api_key".to_string()),
        }
    }

    /// The store keys go to, or a sentence saying there is none.
    fn store(&self) -> Result<Arc<dyn SecretStore>, ApiError> {
        if let Some(store) = &self.secrets {
            return Ok(store.clone());
        }
        if self.keychain_off() {
            return Err(ApiError::Store(
                "The Keychain is switched off (TOPSLATE_KEYCHAIN=off), so no key can be kept."
                    .into(),
            ));
        }
        Ok(Arc::new(KeychainStore::new()))
    }

    /// Whether a key is kept. The key itself is never returned.
    pub fn key_state(&self, provider: KeyProvider) -> Result<KeyState, ApiError> {
        let store = match self.store() {
            Ok(store) => store,
            // A switched-off Keychain holds nothing.
            Err(_) if self.secrets.is_none() && self.keychain_off() => {
                return Ok(KeyState::NotStored);
            }
            Err(e) => return Err(e),
        };
        match store.get(&Self::key_name(provider)) {
            Ok(Some(_)) => Ok(KeyState::Stored),
            Ok(None) => Ok(KeyState::NotStored),
            Err(e) => Err(ApiError::Store(format!(
                "The Keychain could not be read: {e}."
            ))),
        }
    }

    /// Keeps a key. What was typed is checked for the shape of a key (never for being right: only
    /// the service can say that) and is refused, in a sentence that does not repeat it, when it is
    /// plainly not one. It goes to the Keychain and nowhere else.
    pub fn set_key(&self, provider: KeyProvider, typed: &str) -> Result<(), ApiError> {
        let key = typed.trim();
        if key.is_empty() {
            return Err(ApiError::BadKey("Nothing was typed. Paste the key.".into()));
        }
        if key.chars().any(char::is_whitespace) {
            return Err(ApiError::BadKey(
                "A key has no spaces or line breaks in it. Paste only the key.".into(),
            ));
        }
        if key.chars().count() < 20 {
            return Err(ApiError::BadKey(
                "That is too short to be a key. Copy the whole key from the service's page.".into(),
            ));
        }
        let store = self.store()?;
        store
            .set(&Self::key_name(provider), Secret::new(key.to_string()))
            .map_err(|e| ApiError::Store(format!("The Keychain could not keep the key: {e}.")))
    }

    /// Forgets a key. One that is not there is not an error.
    pub fn remove_key(&self, provider: KeyProvider) -> Result<(), ApiError> {
        let store = self.store()?;
        store
            .delete(&Self::key_name(provider))
            .map_err(|e| ApiError::Store(format!("The Keychain could not forget the key: {e}.")))
    }

    /// What the program checks about itself, each in a sentence. A check that fails is a result,
    /// not an error.
    pub fn health(&self) -> Result<Health, ApiError> {
        // Started with the Keychain switched off, whatever the door's own setting: `topslate doctor`
        // would otherwise read the key, and on a new or re-built program that can raise the
        // system's permission dialog and wait for it.
        let (_, answer, _) = self.start_raw_with(
            &["--json".to_string(), "doctor".to_string()],
            &[("TOPSLATE_KEYCHAIN", "off")],
        )?;
        let Some(doctor) = answer else {
            return Err(ApiError::Store("The health checks gave no answer.".into()));
        };
        let mut checks = Vec::new();
        for id in ["data_files", "fonts", "media_helper"] {
            if let Some(check) = doctor.get(id) {
                checks.push(HealthCheck {
                    id: id.to_string(),
                    ok: check["ok"].as_bool().unwrap_or(false),
                    detail: check["detail"].as_str().unwrap_or("").to_string(),
                });
            }
        }
        for sidecar in doctor["sidecars"].as_array().into_iter().flatten() {
            checks.push(HealthCheck {
                id: format!("sidecar:{}", sidecar["name"].as_str().unwrap_or("?")),
                ok: sidecar["ok"].as_bool().unwrap_or(false),
                detail: sidecar["detail"].as_str().unwrap_or("").to_string(),
            });
        }
        Ok(Health { checks })
    }

    /// Removes what the project can make again (the pieces of picture, the sound mixes kept
    /// between renders, and the card's picture) and nothing else. Returns the bytes freed. The script, the database, the
    /// media and the finished videos are the person's and stay.
    pub fn clear_cache(&self, dir: &Path) -> Result<u64, ApiError> {
        let store = open(dir)?;
        let cache = store.cache_dir();
        let mut freed = 0;
        for part in ["segments", "work"] {
            let folder = cache.join(part);
            let bytes = folder_bytes(&folder);
            if folder.is_dir() {
                std::fs::remove_dir_all(&folder).map_err(|e| {
                    ApiError::Store(format!("The cache could not be cleared: {e}."))
                })?;
            }
            freed += bytes;
        }
        // The card's picture is made again whenever the list is asked for.
        let picture = cache.join("thumb.png");
        if let Ok(meta) = std::fs::metadata(&picture) {
            freed += meta.len();
            let _ = std::fs::remove_file(&picture);
        }
        Ok(freed)
    }

    /// The folders in `root` that are projects, newest change first. A folder that is not a project is
    /// left out; a project that cannot be read is listed with a sentence saying why, so one bad
    /// project never hides the rest. A project with a finished video gets a picture made from it.
    pub fn projects(&self, root: &Path) -> Result<Vec<ProjectCard>, ApiError> {
        let entries = std::fs::read_dir(root)
            .map_err(|e| ApiError::Store(format!("The projects folder could not be read: {e}.")))?;
        let mut cards: Vec<ProjectCard> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir() && p.extension().is_some_and(|x| x == PROJECT_EXTENSION))
            .map(|dir| self.card(&dir))
            .collect();
        cards.sort_by(|a, b| {
            b.modified_secs
                .cmp(&a.modified_secs)
                .then(a.title.cmp(&b.title))
        });
        Ok(cards)
    }

    fn card(&self, dir: &Path) -> ProjectCard {
        let stem = dir
            .file_stem()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
        let modified_secs = ["video.spec.md", "project.db"]
            .iter()
            .filter_map(|f| std::fs::metadata(dir.join(f)).ok()?.modified().ok())
            .max()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs());
        let mut card = ProjectCard {
            dir: dir.to_path_buf(),
            title: stem,
            scenes: 0,
            millis: 0,
            modified_secs,
            made: false,
            rendered: false,
            video: None,
            thumbnail: None,
            problem: None,
        };
        match ProjectStore::open(dir) {
            Ok(store) => {
                let project = store.project();
                card.title = project.title.clone();
                card.scenes = project.sequence.scenes.len();
                card.millis = project.sequence.total_duration().to_millis();
                card.made = project
                    .sequence
                    .scenes
                    .iter()
                    .any(|s| s.picture.is_some() || s.voice.is_some() || s.footage.is_some());
            }
            Err(e) => {
                card.problem = Some(format!("This project could not be opened: {e}."));
                return card;
            }
        }
        if let Some(video) = latest_video(&dir.join("renders")) {
            card.rendered = true;
            card.thumbnail = self.thumbnail(dir, &video);
            card.video = Some(video);
        }
        card
    }

    /// A PNG of the video's first moments, kept in the project's cache and made again whenever the
    /// video is newer or the cache was cleared. `None` when the media helper cannot be found.
    fn thumbnail(&self, dir: &Path, video: &Path) -> Option<PathBuf> {
        let out = dir.join("cache").join("thumb.png");
        let newer = |a: &Path, b: &Path| {
            let time = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
            matches!((time(a), time(b)), (Some(x), Some(y)) if x >= y)
        };
        if out.is_file() && newer(&out, video) {
            return Some(out);
        }
        let helper = self
            .env
            .iter()
            .find(|(k, _)| k == "TOPSLATE_FFMPEG_DIR")
            .map(|(_, v)| PathBuf::from(v))
            .or_else(|| std::env::var_os("TOPSLATE_FFMPEG_DIR").map(PathBuf::from))?;
        std::fs::create_dir_all(out.parent()?).ok()?;
        let partial = out.with_file_name(".thumb.partial.png");
        let made = Command::new(helper.join("ffmpeg"))
            .args(["-hide_banner", "-v", "error", "-y", "-ss", "0.5", "-i"])
            .arg(video)
            .args(["-frames:v", "1", "-vf", "scale=480:-2"])
            .arg(&partial)
            .stdin(Stdio::null())
            .status()
            .ok()?;
        if made.success() && std::fs::rename(&partial, &out).is_ok() {
            Some(out)
        } else {
            let _ = std::fs::remove_file(&partial);
            None
        }
    }

    /// Makes the video of a project with the free placeholder pictures, voices and music, and nothing
    /// sent anywhere. The project's own script is used as it is.
    pub fn make_free_video(&self, dir: &Path) -> Result<FirstVideo, ApiError> {
        let free = VideoChoices {
            maker: GenModel::StandIn,
            language: None,
            voice: None,
        };
        match self.make_video(dir, &free, None, |_| {})? {
            VideoAnswer::Made(video) => Ok(video),
            VideoAnswer::NeedsYes { .. } => Err(ApiError::Store(
                "The free video asked for money, which it must not. Nothing was spent.".into(),
            )),
        }
    }

    /// Makes the project's video in its own shape: its pictures, voices and music by `choices.maker`,
    /// then the video. A price above nothing comes back as the price, and nothing is made, unless
    /// `approval` (the person's yes) covers it. `progress` is told how it goes, as it goes.
    pub fn make_video(
        &self,
        dir: &Path,
        choices: &VideoChoices,
        approval: Option<Micros>,
        progress: impl FnMut(Progress),
    ) -> Result<VideoAnswer, ApiError> {
        Ok(match self.video_run(dir, choices, approval, progress)? {
            VideoRun::Made(video) => VideoAnswer::Made(video),
            VideoRun::NeedsYes { estimate, .. } => VideoAnswer::NeedsYes { estimate },
        })
    }

    /// As [`make_video`](Self::make_video), keeping the program's own sentence when it stops for a
    /// price or a limit.
    fn video_run(
        &self,
        dir: &Path,
        choices: &VideoChoices,
        approval: Option<Micros>,
        mut progress: impl FnMut(Progress),
    ) -> Result<VideoRun, ApiError> {
        let dir = std::fs::canonicalize(dir)
            .map_err(|e| ApiError::Store(format!("The project could not be found: {e}.")))?;
        let vertical = open(&dir)?.project().aspect == topslate_core::Aspect::Vertical;
        let home = topslate_data::load()
            .map_err(|e| ApiError::Store(e.to_string()))?
            .home;
        let preset = match (choices.maker, vertical) {
            (GenModel::StandIn, false) => home.free_video_preset,
            (GenModel::StandIn, true) => home.free_video_preset_vertical,
            (_, false) => home.paid_video_preset,
            (_, true) => home.paid_video_preset_vertical,
        };
        let mut args = vec![dir.to_string_lossy().into_owned()];
        match choices.maker {
            GenModel::StandIn => args.push("--stand-in".into()),
            GenModel::PricedStandIn => args.push("--stand-in=priced".into()),
            GenModel::Provider => {}
        }
        args.extend(["--preset".to_string(), preset]);
        if let Some(language) = &choices.language {
            args.extend(["--language".to_string(), language.clone()]);
        }
        if let Some(voice) = &choices.voice {
            args.extend(["--voice".to_string(), voice.clone()]);
        }
        let mut made = 0;
        let mut on_line = |line: &str| {
            if let Some(p) = progress_of(line, &mut made) {
                progress(p);
            }
        };
        let done = match self.run_watched("run", &args, approval, &mut on_line)? {
            Answer::Done(done) => done,
            Answer::NeedsYes { estimate, message } => {
                return Ok(VideoRun::NeedsYes { estimate, message });
            }
            Answer::Failed { message, .. } => return Err(ApiError::Store(message)),
        };
        let render = &done["renders"][0];
        let relative = render["video"]
            .as_str()
            .ok_or_else(|| ApiError::Store("The video was not made.".into()))?;
        // The program names the video from where it was run; the project's own folder is the base.
        let video = if Path::new(relative).is_absolute() {
            PathBuf::from(relative)
        } else {
            dir.parent().unwrap_or(&dir).join(relative)
        };
        let passed = render["checks"]
            .as_array()
            .is_some_and(|c| !c.is_empty() && c.iter().all(|c| c["passed"] == true));
        Ok(VideoRun::Made(FirstVideo {
            video,
            passed,
            spent: Micros(done["generate"]["spent"].as_i64().unwrap_or(0)),
        }))
    }

    /// Has the AI writer (`topslate research`) write the project's script, about the length
    /// `data/home.toml` says. A price above nothing comes back as the price, and nothing is written,
    /// unless `approval` covers it.
    pub fn write_script(
        &self,
        dir: &Path,
        writer: GenModel,
        approval: Option<Micros>,
    ) -> Result<StepAnswer, ApiError> {
        let home = topslate_data::load()
            .map_err(|e| ApiError::Store(e.to_string()))?
            .home;
        let mut args = vec![
            dir.to_string_lossy().into_owned(),
            "--scenes".to_string(),
            home.ai_script_scenes.to_string(),
            "--seconds".to_string(),
            home.ai_script_seconds.to_string(),
        ];
        match writer {
            GenModel::StandIn => args.push("--stand-in".into()),
            GenModel::PricedStandIn => args.push("--stand-in=priced".into()),
            GenModel::Provider => {}
        }
        match self.run("research", &args, approval)? {
            Answer::Done(done) => Ok(StepAnswer::Done {
                spent: Micros(done["research"]["spent"].as_i64().unwrap_or(0)),
            }),
            Answer::NeedsYes { estimate, .. } => Ok(StepAnswer::NeedsYes { estimate }),
            Answer::Failed { message, .. } => Err(ApiError::Store(message)),
        }
    }

    /// A picture file as an address the window can show without a second request: `data:image/png;...`.
    /// `None` when the file cannot be read.
    pub fn picture_data_url(file: &Path) -> Option<String> {
        let bytes = std::fs::read(file).ok()?;
        Some(format!("data:image/png;base64,{}", base64(&bytes)))
    }

    /// Where projects go (a check uses its own folder, so it never reads a person's projects).
    pub fn with_projects_folder(mut self, dir: PathBuf) -> Api {
        self.projects_folder = Some(dir);
        self
    }

    /// Where projects go: the folder set, or by default `~/Movies/<the product's name>`.
    pub fn projects_folder(&self) -> PathBuf {
        if let Some(dir) = &self.projects_folder {
            return dir.clone();
        }
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default();
        home.join("Movies").join(topslate_brand::DISPLAY_NAME)
    }

    /// Makes a project in `root` from an idea in a sentence or two: a folder named from the idea (never
    /// one that is taken), the idea as its title and its point, and a placeholder script of the idea's
    /// own words, one scene a sentence (`topslate draft`), so it costs nothing. A real script from a
    /// text model is a separate, priced step.
    pub fn create_from_idea(&self, root: &Path, idea: &str) -> Result<Created, ApiError> {
        self.create_project(root, idea, &CreateChoices::default())
    }

    /// As [`create_from_idea`](Self::create_from_idea), with Home's choices (the shape).
    pub fn create_project(
        &self,
        root: &Path,
        idea: &str,
        choices: &CreateChoices,
    ) -> Result<Created, ApiError> {
        let idea = idea.trim();
        if idea.is_empty() {
            return Err(ApiError::BadIdea(IdeaProblem::Empty));
        }
        if idea.chars().count() > IDEA_MAX {
            return Err(ApiError::BadIdea(IdeaProblem::TooLong { max: IDEA_MAX }));
        }
        std::fs::create_dir_all(root)
            .map_err(|e| ApiError::Store(format!("The projects folder could not be made: {e}.")))?;
        let title: String = idea
            .chars()
            .take(80)
            .map(|c| if c.is_whitespace() { ' ' } else { c })
            .collect();
        let slug = slug(idea);
        let dir = (1..)
            .map(|n| {
                let name = if n == 1 {
                    slug.clone()
                } else {
                    format!("{slug}-{n}")
                };
                root.join(format!("{name}.{PROJECT_EXTENSION}"))
            })
            .find(|p| !p.exists())
            .expect("an endless range has a free name");
        let dir_arg = dir.to_string_lossy().into_owned();
        let made = self.run(
            "new",
            &[
                dir_arg.clone(),
                "--title".into(),
                title.trim().to_string(),
                "--topic".into(),
                title.trim().to_string(),
                "--thesis".into(),
                idea.to_string(),
                "--shape".into(),
                match choices.shape {
                    Shape::Landscape => "16:9",
                    Shape::Vertical => "9:16",
                }
                .into(),
            ],
            None,
        )?;
        if let Answer::Failed { message, .. } = made {
            return Err(ApiError::Store(message));
        }
        // The free script is the person's own words, one scene a sentence (`topslate draft`): no
        // model, nothing sent, nothing spent. A real script is a separate, priced step.
        match self.run("draft", &[dir_arg], None)? {
            Answer::Done(_) => Ok(Created {
                dir,
                title: title.trim().to_string(),
                spent: Micros::ZERO,
            }),
            Answer::NeedsYes { .. } => Err(ApiError::Store(
                "The free script asked for money, which it must not. Nothing was spent.".into(),
            )),
            Answer::Failed { message, .. } => Err(ApiError::Store(message)),
        }
    }

    /// Makes a first video from a sample script with the free stand-ins: no key, no cost, nothing
    /// sent anywhere. `folder` is where the project and the video go.
    pub fn first_video(&self, folder: &Path) -> Result<FirstVideo, ApiError> {
        std::fs::create_dir_all(folder)
            .map_err(|e| ApiError::Store(format!("The folder could not be made: {e}.")))?;
        let folder = std::fs::canonicalize(folder)
            .map_err(|e| ApiError::Store(format!("The folder could not be found: {e}.")))?;
        let spec = folder.join("first.video.spec.md");
        std::fs::write(&spec, FIRST_SCRIPT).map_err(|e| {
            ApiError::Store(format!("The sample script could not be written: {e}."))
        })?;
        let args = [
            spec.to_string_lossy().into_owned(),
            "--stand-in".to_string(),
            "--preset".to_string(),
            free_preset()?,
        ];
        let done = match self.run("run", &args, None)? {
            Answer::Done(done) => done,
            Answer::NeedsYes { .. } => {
                return Err(ApiError::Store(
                    "The free video asked for money, which it must not. Nothing was spent.".into(),
                ));
            }
            Answer::Failed { message, .. } => return Err(ApiError::Store(message)),
        };
        let render = &done["renders"][0];
        let relative = render["video"]
            .as_str()
            .ok_or_else(|| ApiError::Store("The video was not made.".into()))?;
        let video = folder.join(relative);
        let passed = render["checks"]
            .as_array()
            .is_some_and(|c| !c.is_empty() && c.iter().all(|c| c["passed"] == true));
        Ok(FirstVideo {
            video,
            passed,
            spent: Micros(done["generate"]["spent"].as_i64().unwrap_or(0)),
        })
    }

    /// Like [`start_raw`](Self::start_raw), with more environment for this one start.
    fn start_raw_with(
        &self,
        argv: &[String],
        more_env: &[(&str, &str)],
    ) -> Result<(bool, Option<Value>, String), ApiError> {
        self.start_raw_watched(argv, more_env, &mut |_| {})
    }

    /// Starts the program and waits for it, telling `on_line` each line it writes to its progress
    /// stream as it comes. Its answer is read at the same time, so neither stream can fill and stop it.
    fn start_raw_watched(
        &self,
        argv: &[String],
        more_env: &[(&str, &str)],
        on_line: &mut dyn FnMut(&str),
    ) -> Result<(bool, Option<Value>, String), ApiError> {
        use std::io::{BufRead, BufReader, Read};
        let mut command = Command::new(&self.exe);
        command
            .args(argv)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for (key, value) in &self.env {
            command.env(key, value);
        }
        for (key, value) in more_env {
            command.env(key, value);
        }
        let mut child = command
            .spawn()
            .map_err(|e| ApiError::CouldNotStart(e.to_string()))?;
        let mut out = child.stdout.take();
        let reading = std::thread::spawn(move || {
            let mut text = String::new();
            if let Some(out) = out.as_mut() {
                let _ = out.read_to_string(&mut text);
            }
            text
        });
        let mut said = String::new();
        if let Some(err) = child.stderr.take() {
            for line in BufReader::new(err).lines().map_while(Result::ok) {
                on_line(&line);
                said.push_str(&line);
                said.push('\n');
            }
        }
        let status = child
            .wait()
            .map_err(|e| ApiError::CouldNotStart(e.to_string()))?;
        let stdout = reading.join().unwrap_or_default();
        let answer: Option<Value> = serde_json::from_str(stdout.trim()).ok();
        let tail = said.trim();
        let output_ok = status.success();
        // The cut must fall between characters: the output may be in any script.
        let mut from = tail.len().saturating_sub(STDERR_KEPT);
        while !tail.is_char_boundary(from) {
            from += 1;
        }
        Ok((output_ok, answer, tail[from..].to_string()))
    }

    fn start(&self, argv: &[String], on_line: &mut dyn FnMut(&str)) -> Result<Answer, ApiError> {
        let (success, answer, tail) = self.start_raw_watched(argv, &[], on_line)?;
        let error = answer
            .as_ref()
            .and_then(|v| v.get("error"))
            .filter(|e| e.is_object());
        if let Some(error) = error {
            let message = error["message"].as_str().unwrap_or("it did not finish");
            if error["code"] == "needs_approval" {
                return Ok(Answer::NeedsYes {
                    estimate: Micros(error["estimate"].as_i64().unwrap_or(0)),
                    message: message.to_string(),
                });
            }
            return Ok(Answer::Failed {
                code: error["code"].as_str().unwrap_or("failed").to_string(),
                message: message.to_string(),
            });
        }
        match (success, answer) {
            (true, Some(value)) => Ok(Answer::Done(value)),
            (success, _) => {
                let what = if success {
                    "The command finished but its answer was not understood."
                } else {
                    "The command stopped before it finished."
                };
                Ok(Answer::Failed {
                    code: "failed".into(),
                    message: format!("{what} {tail}").trim_end().to_string(),
                })
            }
        }
    }

    /// What the project holds and what is wrong with it. Looking changes nothing: a spec file
    /// changed by hand is reported, never taken in.
    pub fn project(&self, dir: &Path) -> Result<ProjectView, ApiError> {
        let store = open(dir)?;
        let project = store.project();
        let spec = match store.spec_status().map_err(store_error)? {
            SpecStatus::InSync => SpecState::InSync,
            SpecStatus::ChangedOnDisk => SpecState::ChangedOnDisk,
            SpecStatus::InvalidOnDisk(why) => SpecState::Invalid(why),
            SpecStatus::Missing => SpecState::Missing,
        };
        let scenes = project
            .sequence
            .scenes
            .iter()
            .map(|scene| SceneView {
                id: scene.id.to_string(),
                title: scene.title.clone(),
                millis: scene.duration.to_millis(),
                footage: scene.footage.as_ref().map(|f| f.file.clone()),
            })
            .collect();
        let title = project.title.clone();
        drop(store);
        let problems = match self.run("status", &[dir.to_string_lossy().into_owned()], None)? {
            Answer::Done(status) => status["problems"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|p| Problem {
                    blocking: p["severity"] == "blocking",
                    message: p["message"].as_str().unwrap_or("").to_string(),
                    scene: p["scene"].as_str().map(str::to_string),
                })
                .collect(),
            _ => Vec::new(),
        };
        Ok(ProjectView {
            title,
            scenes,
            spec,
            problems,
        })
    }

    /// The models the Generate screen can run today, for each kind: the free placeholders, and the
    /// provider's own models named in the data files (priced, needing a key).
    pub fn generate_models(&self) -> Vec<ModelChoice> {
        let Ok(data) = topslate_data::load() else {
            return Vec::new();
        };
        let provider = data.gemini.name.clone();
        let mut out = Vec::new();
        for (kind, name) in [
            (GenKind::Picture, data.gemini.image.model.clone()),
            (GenKind::Voice, data.gemini.speech.model.clone()),
            (GenKind::Music, data.gemini.music.model.clone()),
        ] {
            out.push(ModelChoice {
                kind,
                model: GenModel::StandIn,
                name: "stand-in".to_string(),
                maker: topslate_brand::DISPLAY_NAME.to_string(),
                free: true,
                needs_key: false,
            });
            out.push(ModelChoice {
                kind,
                model: GenModel::Provider,
                name,
                maker: provider.clone(),
                free: false,
                needs_key: true,
            });
        }
        out
    }

    fn make_args(dir: &Path, ask: &MakeAsk) -> Result<Vec<String>, ApiError> {
        if ask.prompt.trim().is_empty() {
            return Err(ApiError::BadIdea(IdeaProblem::Empty));
        }
        let mut args = vec![
            dir.to_string_lossy().into_owned(),
            ask.kind.word().to_string(),
            "--prompt".to_string(),
            ask.prompt.trim().to_string(),
        ];
        if let Some(shape) = &ask.shape {
            args.extend(["--shape".to_string(), shape.clone()]);
        }
        if let Some(voice) = &ask.voice {
            args.extend(["--voice".to_string(), voice.clone()]);
        }
        match ask.model {
            GenModel::StandIn => args.push("--stand-in".to_string()),
            GenModel::PricedStandIn => args.push("--stand-in=priced".to_string()),
            GenModel::Provider => {}
        }
        Ok(args)
    }

    /// What making `ask` would cost now; nothing is made.
    pub fn make_price(&self, dir: &Path, ask: &MakeAsk) -> Result<Micros, ApiError> {
        let mut args = Self::make_args(dir, ask)?;
        args.push("--price-only".to_string());
        match self.run("make", &args, None)? {
            Answer::Done(done) => Ok(Micros(done["estimate"]["total"].as_i64().unwrap_or(0))),
            Answer::NeedsYes { estimate, .. } => Ok(estimate),
            Answer::Failed { message, .. } => Err(ApiError::Store(message)),
        }
    }

    /// Makes `ask`. `approval` is an amount the person said yes to; without one, a priced make comes
    /// back as the price, and nothing is made.
    pub fn make_one(
        &self,
        dir: &Path,
        ask: &MakeAsk,
        approval: Option<Micros>,
    ) -> Result<MakeAnswer, ApiError> {
        let args = Self::make_args(dir, ask)?;
        match self.run("make", &args, approval)? {
            Answer::Done(done) => {
                let made = &done["made"];
                let file = made["file"].as_str().map(PathBuf::from).ok_or_else(|| {
                    ApiError::Store("The program did not say what it made.".into())
                })?;
                Ok(MakeAnswer::Made(Made {
                    kind: ask.kind,
                    file,
                    spent: Micros(made["spent"].as_i64().unwrap_or(0)),
                    reused: made["reused"].as_bool().unwrap_or(false),
                }))
            }
            Answer::NeedsYes { estimate, .. } => Ok(MakeAnswer::NeedsYes { estimate }),
            Answer::Failed { message, .. } => Err(ApiError::Store(message)),
        }
    }

    /// Every picture, voice and music track made in the project, newest first. Reads only.
    pub fn history(&self, dir: &Path) -> Result<Vec<Generated>, ApiError> {
        let store = open(dir)?;
        let mut out = Vec::new();
        for job in store.jobs().map_err(store_error)? {
            let Some(kind) = GenKind::from_job(&job.kind) else {
                continue;
            };
            if job.state != topslate_store::JobState::Succeeded {
                continue;
            }
            let request: Value = serde_json::from_str(&job.request_json).unwrap_or(Value::Null);
            let prompt = request["prompt"]
                .as_str()
                .or_else(|| request["text"].as_str())
                .unwrap_or("")
                .to_string();
            let file = job
                .result_json
                .as_deref()
                .and_then(|r| serde_json::from_str::<Value>(r).ok())
                .and_then(|r| {
                    r["asset"]
                        .as_str()
                        .and_then(topslate_core::AssetHash::parse)
                })
                .and_then(|hash| store.asset_path(&hash));
            out.push(Generated {
                kind,
                prompt,
                model: job.model.clone(),
                spent: job.actual.unwrap_or(Micros::ZERO),
                file,
                when_ms: job.created_at_ms,
            });
        }
        // The store lists oldest first (by time, then by the order written), so the reverse is newest
        // first even for two made in the same millisecond.
        out.reverse();
        Ok(out)
    }

    /// Which kept key a provider uses, when it is one the app keeps.
    fn key_of(provider: &str) -> Option<KeyProvider> {
        match provider {
            "gemini" => Some(KeyProvider::Gemini),
            "anthropic" => Some(KeyProvider::Anthropic),
            _ => None,
        }
    }

    /// Whether `provider` needs a key and whether one is kept. A Keychain that cannot be read
    /// counts as no key kept.
    fn key_need(&self, provider: &str, data: &topslate_data::Data) -> KeyNeed {
        if let Some(name) = provider.strip_prefix("openai-compatible:") {
            let needs = data
                .compatible
                .profile(name)
                .is_some_and(|p| p.key_name.is_some());
            return if needs {
                KeyNeed::NeedsKey { kept: false }
            } else {
                KeyNeed::NoKey
            };
        }
        match Self::key_of(provider) {
            Some(which) => KeyNeed::NeedsKey {
                kept: matches!(self.key_state(which), Ok(KeyState::Stored)),
            },
            None => KeyNeed::NoKey,
        }
    }

    /// Every provider and model the registry holds, in its order (the free placeholders first).
    /// Reads only, and sends nothing anywhere.
    pub fn models(&self) -> Vec<ProviderShown> {
        let Ok(data) = topslate_data::load() else {
            return Vec::new();
        };
        let registry = topslate_providers::registry::Registry::built_in(&data);
        let mut out: Vec<ProviderShown> = Vec::new();
        for entry in &registry.entries {
            let model = ModelShown {
                id: entry.id.clone(),
                name: entry.name.clone(),
                makes: entry.capabilities.clone(),
                slow: entry.job == topslate_data::catalog::Job::Async,
                price: PriceShown::of(&entry.price),
                read_on: entry.read_on.clone(),
                source: entry.source.clone(),
            };
            match out.iter_mut().find(|p| p.id == entry.provider) {
                Some(p) => p.models.push(model),
                None => out.push(ProviderShown {
                    id: entry.provider.clone(),
                    name: entry.provider_name.clone(),
                    key: self.key_need(&entry.provider, &data),
                    models: vec![model],
                }),
            }
        }
        out
    }

    /// Every model that makes `capability`, with its provider's id.
    pub fn models_that_make(
        &self,
        capability: topslate_data::catalog::Capability,
    ) -> Vec<(String, ModelShown)> {
        self.models()
            .into_iter()
            .flat_map(|p| {
                let id = p.id.clone();
                p.models
                    .into_iter()
                    .filter(move |m| m.makes.contains(&capability))
                    .map(move |m| (id.clone(), m))
            })
            .collect()
    }

    /// Checks `provider`, only because a person asked: the placeholders need nothing; a provider
    /// with a kept key is asked whether the key works (free: it lists the models, nothing is made).
    pub fn check_provider(&self, provider: &str) -> ProviderCheck {
        let Ok(data) = topslate_data::load() else {
            return ProviderCheck::Unknown;
        };
        let registry = topslate_providers::registry::Registry::built_in(&data);
        if !registry.providers().iter().any(|p| p == provider) {
            return ProviderCheck::Unknown;
        }
        if provider == "stand-in" {
            return ProviderCheck::Ready;
        }
        match self.key_need(provider, &data) {
            KeyNeed::NoKey => ProviderCheck::NotChecked,
            KeyNeed::NeedsKey { kept: false } => ProviderCheck::NoKey,
            KeyNeed::NeedsKey { kept: true } => {
                let Some(which) = Self::key_of(provider) else {
                    return ProviderCheck::NotChecked;
                };
                let name = match which {
                    KeyProvider::Gemini => "gemini",
                    KeyProvider::Anthropic => "anthropic",
                };
                match self.run("key test", &[name.to_string()], None) {
                    Ok(Answer::Done(_)) => ProviderCheck::KeyWorks,
                    Ok(Answer::Failed { message, .. }) => ProviderCheck::Problem(message),
                    Ok(Answer::NeedsYes { .. }) => ProviderCheck::Problem(
                        "the check asked for money, which it must not; nothing was spent".into(),
                    ),
                    Err(e) => ProviderCheck::Problem(e.to_string()),
                }
            }
        }
    }

    /// Makes one edit: the program's own `topslate edit` command, so it is exactly that command. An
    /// edit the file does not allow is refused in the program's words, and nothing changes.
    pub fn edit(&self, dir: &Path, op: &EditOp) -> Result<EditDone, ApiError> {
        let frames = |n: &i64| format!("{n}f");
        let d = dir.to_string_lossy().into_owned();
        let (command, args): (&str, Vec<String>) = match op {
            EditOp::Split { at_frame } => {
                ("edit split", vec![d, format!("--at={}", frames(at_frame))])
            }
            EditOp::Trim {
                scene,
                by_frames,
                head,
            } => {
                let mut args = vec![d, scene.clone(), format!("--by={}", frames(by_frames))];
                if *head {
                    args.push("--head".into());
                }
                ("edit trim", args)
            }
            EditOp::Roll { scene, by_frames } => (
                "edit roll",
                vec![d, scene.clone(), format!("--by={}", frames(by_frames))],
            ),
            EditOp::Delete { scene } => ("edit delete", vec![d, scene.clone()]),
            EditOp::Move { scene, to } => (
                "edit move",
                vec![d, scene.clone(), "--to".into(), to.to_string()],
            ),
        };
        self.edit_answer(self.run(command, &args, None)?)
    }

    /// Takes back the last edit.
    pub fn undo(&self, dir: &Path) -> Result<EditDone, ApiError> {
        self.edit_answer(self.run("undo", &[dir.to_string_lossy().into_owned()], None)?)
    }

    /// Makes the last edit taken back again.
    pub fn redo(&self, dir: &Path) -> Result<EditDone, ApiError> {
        self.edit_answer(self.run("redo", &[dir.to_string_lossy().into_owned()], None)?)
    }

    /// Whether an edit can be taken back or made again now. Reads only.
    pub fn edit_state(&self, dir: &Path) -> Result<EditDone, ApiError> {
        let store = open(dir)?;
        Ok(EditDone {
            can_undo: store.can_undo(),
            can_redo: store.can_redo(),
        })
    }

    fn edit_answer(&self, answer: Answer) -> Result<EditDone, ApiError> {
        match answer {
            Answer::Done(done) => Ok(EditDone {
                can_undo: done["can_undo"].as_bool().unwrap_or(false),
                can_redo: done["can_redo"].as_bool().unwrap_or(false),
            }),
            Answer::Failed { message, .. } => Err(ApiError::EditRefused(message)),
            Answer::NeedsYes { .. } => Err(ApiError::EditRefused(
                "an edit asked for money, which it must not; nothing changed".into(),
            )),
        }
    }

    /// Takes a spec file that was changed outside the app into the project. A separate step, asked
    /// for by the person: looking at a project never does it.
    pub fn take_in_spec(&self, dir: &Path) -> Result<(), ApiError> {
        let mut store = open(dir)?;
        store.apply_spec_from_disk().map_err(store_error)?;
        Ok(())
    }

    /// Free space on this Mac's disk, in bytes (the disk the app's own folder is on).
    pub fn free_bytes(&self) -> Result<u64, ApiError> {
        // The nearest folder that exists: the app's own may not have been made yet.
        let mut at = self.data_dir();
        while !at.is_dir() {
            if !at.pop() {
                break;
            }
        }
        topslate_pipeline::free_disk_bytes(&at)
            .map_err(|e| ApiError::Store(format!("The free space could not be read: {e}.")))
    }

    /// Free disk, what the project holds, and how much of that can be made again.
    pub fn disk(&self, dir: &Path) -> Result<DiskView, ApiError> {
        let store = open(dir)?;
        let free = topslate_pipeline::free_disk_bytes(store.dir())
            .map_err(|e| ApiError::Store(format!("The free space could not be read: {e}.")))?;
        Ok(DiskView {
            free_bytes: free,
            project_bytes: folder_bytes(store.dir()),
            cache_bytes: folder_bytes(&store.cache_dir()),
        })
    }
}

fn open(dir: &Path) -> Result<ProjectStore, ApiError> {
    ProjectStore::open(dir).map_err(|e| match e {
        StoreError::NotAProject(path) => ApiError::NotAProject(path),
        other => ApiError::Store(other.to_string()),
    })
}

fn store_error(e: StoreError) -> ApiError {
    ApiError::Store(e.to_string())
}

/// The bytes in every file below `dir`. A link is counted as a link, never followed.
fn folder_bytes(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| match entry.file_type() {
            Ok(kind) if kind.is_dir() => folder_bytes(&entry.path()),
            Ok(kind) if kind.is_file() => entry.metadata().map_or(0, |m| m.len()),
            _ => 0,
        })
        .sum()
}

/// A person at the keyboard: the command's own gate checks the price, and a person's approval has
/// no ceiling (as on the command line).
fn person_context() -> Context {
    let everything = Micros(i64::MAX);
    Context {
        level: Level::Make,
        room: Room {
            project: everything,
            day: everything,
        },
        approval: None,
        max_approve: everything,
        auto_spend: Micros::ZERO,
        publishing: Publishing {
            standing: Vec::new(),
            max_per_day: 0,
            published_today: 0,
        },
    }
}
