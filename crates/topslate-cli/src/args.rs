//! The command line's shape.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};
use topslate_core::Micros;
use topslate_providers::ImageSize;

#[derive(Parser)]
#[command(
    name = topslate_brand::BINARY_NAME,
    about = "Turn a script into finished videos.",
    version,
    arg_required_else_help = true
)]
pub struct Cli {
    /// Print one JSON value on standard output instead of text. Progress and
    /// messages go to standard error either way.
    #[arg(long, global = true)]
    pub json: bool,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Create a project folder, from a spec file or from a brief (a title and
    /// the argument the video makes).
    New {
        project_dir: PathBuf,
        /// An existing spec file.
        #[arg(long)]
        spec: Option<PathBuf>,
        #[arg(long)]
        title: Option<String>,
        /// What the video is about. Defaults to the title.
        #[arg(long)]
        topic: Option<String>,
        /// The argument the video makes, in a sentence or two.
        #[arg(long)]
        thesis: Option<String>,
        /// The video's shape, with a brief: 16:9 (wide, the default) or 9:16 (tall, for phones).
        #[arg(long, value_name = "16:9|9:16")]
        shape: Option<String>,
    },
    /// Research the brief and propose a script: scenes with narration,
    /// camera moves and callouts, written into the spec file.
    Research {
        project_dir: PathBuf,
        /// About how many scenes.
        #[arg(long, default_value_t = 12, value_parser = clap::value_parser!(u32).range(1..=60))]
        scenes: u32,
        /// About how many seconds in all.
        #[arg(long, default_value_t = 80, value_parser = clap::value_parser!(u32).range(10..=3600))]
        seconds: u32,
        #[command(flatten)]
        provider: Provider,
        #[command(flatten)]
        spend: Spend,
    },
    /// Write a free placeholder script from the brief's own words: one scene a sentence. No model,
    /// nothing sent anywhere, no cost. It replaces the script; `topslate research` writes a real one.
    Draft { project_dir: PathBuf },
    /// Show a project: scenes, problems, spending, finished videos.
    Status { project_dir: PathBuf },
    /// Bring your own video files into a project. Each is checked before it is
    /// copied; a small steady copy (a proxy) is made for previews when the
    /// original is larger than 1080p, has uneven frames, or is ProRes.
    Import {
        project_dir: PathBuf,
        #[arg(required = true)]
        files: Vec<PathBuf>,
    },
    /// List the video files imported into a project.
    Assets { project_dir: PathBuf },
    /// Write the cut for another editor: `--otio FILE` (OpenTimelineIO) and/or
    /// `--edl FILE` (CMX3600, footage only). An existing file is not replaced.
    ExportTimeline {
        project_dir: PathBuf,
        #[arg(long, value_name = "FILE")]
        otio: Option<PathBuf>,
        #[arg(long, value_name = "FILE")]
        edl: Option<PathBuf>,
        /// The export size for a made scene's piece. Default: landscape-1080 or
        /// vertical-1080, whichever the project's shape is.
        #[arg(long, value_name = "NAME")]
        piece_preset: Option<String>,
    },
    /// Cut and trim scenes. Every edit is kept in the project's history and
    /// can be taken back with `topslate undo`. Times are seconds (`2.5`) or
    /// frames (`48f`); a minus sign means earlier or shorter.
    Edit {
        project_dir: PathBuf,
        #[command(subcommand)]
        action: EditAction,
    },
    /// Hear the words of the videos you imported, with the time of each word. Uses the local
    /// recogniser (`whisper-small`, free, on this computer) unless another is named; the
    /// provider's own recogniser costs money and asks first.
    Transcribe {
        project_dir: PathBuf,
        /// The sidecar that hears the words, by its name in `data/sidecars.toml`; `default` means
        /// the provider's own recogniser (paid). Default: whisper-small.
        #[arg(long, value_name = "NAME")]
        recogniser: Option<String>,
        /// The language spoken, such as en, hi or mr. Left out, the recogniser decides.
        #[arg(long)]
        language: Option<String>,
        /// Use a sidecar whose model file is not in `data/models.toml`.
        #[arg(long)]
        allow_unlisted_model: bool,
        #[command(flatten)]
        provider: Provider,
        #[command(flatten)]
        spend: Spend,
    },
    /// List the words heard in the project's footage scenes, numbered, with their times.
    Transcript { project_dir: PathBuf },
    /// Ask for the best moments of the heard words. The answer is checked: inside the
    /// transcript, within the length, no shared words. A moment that misses a sentence
    /// is moved to the nearest one, and the move is said. `--stand-in` picks evenly
    /// spaced moments and spends nothing.
    Highlights {
        project_dir: PathBuf,
        /// How many moments.
        #[arg(long, default_value_t = 5, value_parser = clap::value_parser!(u32).range(1..=20))]
        count: u32,
        /// The shortest and longest a moment may be, in seconds, as `30-60`.
        #[arg(long, default_value = "30-60")]
        seconds: String,
        #[command(flatten)]
        provider: Provider,
        #[command(flatten)]
        spend: Spend,
    },
    /// Make one 9:16 project for each highlight, with the footage and its words as captions.
    Clips { project_dir: PathBuf },
    /// Cut footage by its words: chosen words, long pauses, filler words. Everything asked for
    /// is cut as one edit, so one `topslate undo` takes it all back. A cut never clips a word.
    Cut {
        project_dir: PathBuf,
        /// Words to remove, by their numbers in `topslate transcript`: `120-145`. May be repeated.
        #[arg(long, value_name = "FROM-TO")]
        words: Vec<String>,
        /// Shorten every silence longer than this many seconds.
        #[arg(long, value_name = "SECONDS")]
        pauses_over: Option<f64>,
        /// Remove filler words ("um", and words such as "तो" only when they stand alone; the
        /// lists are in `data/fillers.toml`).
        #[arg(long)]
        fillers: bool,
    },
    /// Take back the last edit.
    Undo { project_dir: PathBuf },
    /// Make again the edit that was last taken back.
    Redo { project_dir: PathBuf },
    /// Show what the remaining paid work would cost. Spends nothing.
    Estimate {
        project_dir: PathBuf,
        #[command(flatten)]
        provider: Provider,
        #[command(flatten)]
        make: Make,
    },
    /// Make the pictures, voices, word timings and music.
    Generate {
        project_dir: PathBuf,
        #[command(flatten)]
        provider: Provider,
        #[command(flatten)]
        make: Make,
        #[command(flatten)]
        spend: Spend,
    },
    /// Make one picture, voice or music track from your own words, kept in the project. A price
    /// above nothing stops and says the price unless `--approve` covers it; `--price-only` says the
    /// price and makes nothing. The same request made before is reused for free.
    Make {
        project_dir: PathBuf,
        /// What to make.
        #[arg(value_enum)]
        what: MakeWhat,
        /// The picture, the music or the video described, the words the voice says, or how to
        /// change a picture. An upscale and a lip sync need none.
        #[arg(long)]
        prompt: Option<String>,
        /// The picture's shape: 16:9 or 9:16. Default: the project's.
        #[arg(long, value_name = "16:9|9:16")]
        shape: Option<String>,
        /// The voice. Default: the project's last choice, else Kore.
        #[arg(long)]
        voice: Option<String>,
        /// Language code for the voice, such as `en` or `mr`.
        #[arg(long)]
        language: Option<String>,
        /// Picture size. Default: the project's last choice, else 2k.
        #[arg(long, value_enum)]
        image_size: Option<Size>,
        /// A video's first frame: a picture.
        #[arg(long, value_name = "FILE")]
        first_frame: Option<PathBuf>,
        /// A video's last frame: a picture.
        #[arg(long, value_name = "FILE")]
        last_frame: Option<PathBuf>,
        /// The picture to change (image-edit) or to make larger (upscale).
        #[arg(long, value_name = "FILE")]
        picture: Option<PathBuf>,
        /// The video to lay a voice on (lipsync) or to make larger (upscale).
        #[arg(long, value_name = "FILE")]
        video: Option<PathBuf>,
        /// The voice to lay on the video (lipsync).
        #[arg(long, value_name = "FILE")]
        sound: Option<PathBuf>,
        /// A video's length in seconds.
        #[arg(long, default_value_t = 5, value_parser = clap::value_parser!(u32).range(1..=60))]
        seconds: u32,
        /// Say the price and make nothing.
        #[arg(long)]
        price_only: bool,
        #[command(flatten)]
        provider: Provider,
        #[command(flatten)]
        spend: Spend,
    },
    /// Finish the slow jobs (video, picture edits, lip sync, upscales) a stopped program left
    /// started at the provider: each is waited for and collected, never started again.
    Resume {
        project_dir: PathBuf,
        #[command(flatten)]
        provider: Provider,
    },
    /// Write the finished videos.
    Render {
        project_dir: PathBuf,
        #[command(flatten)]
        presets: Presets,
        /// Copy the picture from the footage, key frame to key frame, instead of drawing it again,
        /// when every scene is footage from one video that already has the export's size, frame
        /// rate and codec and has no captions drawn on it. Says why when it cannot.
        #[arg(long)]
        copy: bool,
    },
    /// The whole way: spec file (or project) to finished videos.
    Run {
        /// A spec file, or a project folder.
        target: PathBuf,
        #[command(flatten)]
        provider: Provider,
        #[command(flatten)]
        make: Make,
        #[command(flatten)]
        spend: Spend,
        #[command(flatten)]
        presets: Presets,
    },
    /// Check that everything the tool needs is in place.
    Doctor,
    /// List every command and its options. With --json, as data an agent can read.
    Commands,
    /// Serve the studio to an AI agent over MCP, on standard input and output. The agent can reach
    /// only the --root folders, can approve spending only up to --max-approve in one call, and has
    /// no tool that deletes, changes a limit or reads the key.
    Mcp {
        /// A folder the agent may use. Give it once for each folder.
        #[arg(long = "root", required = true, value_name = "DIR")]
        roots: Vec<PathBuf>,
        /// The most one call may approve to spend.
        #[arg(long, value_parser = parse_money, value_name = "DOLLARS", default_value = "1.00")]
        max_approve: Micros,
        /// How much the agent may do: 0 advise (read only), 1 draft (also edit the script and
        /// render, spend nothing), 2 make (also generate, within your limits). Default 2. Nothing
        /// an agent says raises it.
        #[arg(long, value_parser = clap::value_parser!(u8).range(0..=2), default_value_t = 2, value_name = "LEVEL")]
        level: u8,
    },
    /// Keep, check or remove an AI provider's API key in the macOS Keychain.
    Key {
        #[command(subcommand)]
        action: KeyAction,
    },
    /// Talk to an AI assistant about a project, in the terminal. It uses the same tools, folder
    /// guard and limits as `topslate mcp`, shows what it plans before it acts, and never spends money
    /// without asking you the price. Everything is recorded in the project's `logs` folder, and a
    /// later chat can go on from it with `--resume`.
    Chat {
        project_dir: PathBuf,
        /// Which model answers: `gemini` (your Gemini key), `anthropic` (your Anthropic key), or
        /// `openai-compatible` (a text service from `data/providers/openai-compatible.toml`, with
        /// `--profile`).
        #[arg(long = "with", value_enum, value_name = "MODEL")]
        with: ChatModelKind,
        /// With `openai-compatible`: which service (`local` is a server on this computer).
        #[arg(long, value_name = "NAME")]
        profile: Option<String>,
        /// The model's name, if not the usual one for the service (see `data/providers/`).
        #[arg(long, value_name = "MODEL")]
        model: Option<String>,
        /// How much the assistant may do: 0 advise (read only), 1 draft (also edit the script and
        /// render, spend nothing), 2 make (also generate, after you approve the price). Default 2.
        #[arg(long, value_parser = clap::value_parser!(u8).range(0..=2), default_value_t = 2, value_name = "LEVEL")]
        level: u8,
        /// The most you can approve for one `generate` in this chat.
        #[arg(long, value_parser = parse_money, value_name = "DOLLARS", default_value = "1.00")]
        max_approve: Micros,
        /// Go on from an earlier chat: `latest`, or the path of one of its logs.
        #[arg(long, value_name = "LOG")]
        resume: Option<String>,
    },
    /// Work with spec files (`video.spec.md`) without making a project.
    Spec {
        #[command(subcommand)]
        action: SpecAction,
    },
    /// The model registry: the local models this program knows, with the licence, size and hash of
    /// each (`data/models.toml`).
    Models {
        #[command(subcommand)]
        action: ModelsAction,
    },
    /// Sidecars: local models that run as separate programs (`docs/dev/sidecar-protocol.md`).
    Sidecar {
        #[command(subcommand)]
        action: SidecarAction,
    },
}

#[derive(Subcommand)]
pub enum ModelsAction {
    /// List the registered models: what each is for, its licence and where that was read, whether
    /// it is gated, its size and where to get it. Downloads nothing.
    List,
    /// Say whether a file on this computer is one of the registered models, by its SHA-256. Reads
    /// the file only. A file that is not registered ends the command with exit code 1.
    Check { file: PathBuf },
}

#[derive(Subcommand)]
pub enum SidecarAction {
    /// Be a stand-in sidecar: speak the sidecar protocol on standard input and output with no
    /// model. As `speech` it writes a quiet tone for each request; as `transcribe` it returns evenly
    /// spaced words. Free. It is what `--voice-provider stand-in-voice` and
    /// `--recogniser stand-in-recogniser` run, and an example of a sidecar.
    StandIn { kind: StandInKind },
    /// Be the whisper.cpp sidecar: hear word timings with `whisper-cli` and a model file in
    /// `~/Library/Application Support/TopSlate/models` (or `TOPSLATE_MODELS_DIR`). Downloads nothing.
    Whisper {
        /// The model file's name in the models folder, such as `ggml-small.bin`.
        #[arg(long, value_name = "FILE")]
        model: String,
    },
    /// Be the Indic Parler-TTS voice: runs `tools/parler/sidecar.py` (built into this program) with
    /// the Python environment in `~/Library/Application Support/TopSlate/sidecars/parler`, offline, and
    /// the model in the models folder (`indic-parler-tts`). Downloads nothing.
    Parler {
        /// The model's speaker for a language, as `hi=Divya`; repeat for each language.
        #[arg(long, value_name = "LANGUAGE=NAME")]
        speaker: Vec<String>,
        /// Every speaker the model has for a language, as `hi=Rohit,Divya`; a voice named here is
        /// used as it is, any other name means the language's default speaker.
        #[arg(long, value_name = "LANGUAGE=NAMES")]
        known: Vec<String>,
    },
}

#[derive(Copy, Clone, ValueEnum)]
pub enum StandInKind {
    Speech,
    Transcribe,
}

/// The model that answers in `topslate chat`.
#[derive(Copy, Clone, ValueEnum)]
pub enum ChatModelKind {
    Gemini,
    Anthropic,
    OpenaiCompatible,
}

#[derive(Subcommand)]
pub enum SpecAction {
    /// Check a spec file: that it opens, that every scene can be made into a video, and anything
    /// that works but may not be what was meant. Reads the file only; makes nothing and spends
    /// nothing. The format is described in `spec/SPEC.md`.
    Check { file: PathBuf },
}

#[derive(Subcommand)]
pub enum KeyAction {
    /// Store the key. It is typed at a hidden prompt, never as an argument.
    Set {
        provider: KeyProvider,
        /// With `openai-compatible`: which service of `data/providers/openai-compatible.toml`.
        #[arg(long, value_name = "NAME")]
        profile: Option<String>,
    },
    /// Check that the key is accepted and the configured models exist. Free.
    /// With --spend (Gemini only), also makes one picture, one short recording and one
    /// transcription (about four cents) to prove each call works.
    Test {
        provider: KeyProvider,
        /// With `openai-compatible`: which service of `data/providers/openai-compatible.toml`.
        #[arg(long, value_name = "NAME")]
        profile: Option<String>,
        #[arg(long)]
        spend: bool,
        /// With --spend: permission to spend up to this many dollars.
        #[arg(long, value_parser = parse_money, value_name = "DOLLARS")]
        approve: Option<Micros>,
    },
    /// Remove the key from the Keychain.
    Delete {
        provider: KeyProvider,
        /// With `openai-compatible`: which service of `data/providers/openai-compatible.toml`.
        #[arg(long, value_name = "NAME")]
        profile: Option<String>,
    },
}

/// Whose key. `gemini` makes pictures, voices, music and text; `anthropic` is for the AI agent;
/// `openai-compatible` needs `--profile` and is for a text service that has a key.
#[derive(Copy, Clone, ValueEnum)]
pub enum KeyProvider {
    Gemini,
    Anthropic,
    OpenaiCompatible,
}

#[derive(Args, Clone)]
pub struct Provider {
    /// Use free stand-in providers that make placeholder pictures and tones,
    /// instead of the real AI provider. `--stand-in=priced` also shows real
    /// prices and amounts, still without calling anything.
    #[arg(long, num_args = 0..=1, default_missing_value = "free", require_equals = true, value_name = "free|priced")]
    pub stand_in: Option<StandIn>,
    /// The text model for research and the script, by name, instead of the usual one. The names
    /// and prices are in `data/providers/gemini.toml`; `topslate key test gemini` says which the key can use.
    #[arg(long, value_name = "MODEL")]
    pub text_model: Option<String>,
    /// Where research and the script come from, instead of Gemini: a text service that speaks the
    /// OpenAI chat protocol, named in `data/providers/openai-compatible.toml` (`local` is a server
    /// on this computer, such as Ollama). With it, `--text-model` names one of that service's
    /// models. Such a service cannot search the web, so research then has no sources. Pictures,
    /// voices and music still come from the usual provider.
    #[arg(long, value_name = "NAME")]
    pub text_provider: Option<String>,
    /// What to do when a text model or picture size that is asked for is not offered: `stop`
    /// (the default) refuses and says what is offered; `upgrade` uses the nearest one that costs
    /// more or is larger; `downgrade` the nearest that costs less or is smaller. What was used
    /// instead, and its price, is told. Only text models and picture sizes can be replaced.
    #[arg(long, value_enum, value_name = "upgrade|downgrade|stop")]
    pub if_unavailable: Option<IfUnavailableArg>,
    /// Call no cloud service. Every step must be done on this computer: pictures with
    /// `--pictures`, voices with `--voices` or `--voice-provider`, word timings with `--recogniser`
    /// or `--no-transcribe`, no music (`--no-music`), research with `--text-provider local`; or
    /// `--stand-in`. A step that would use the cloud stops the command before anything is made,
    /// and says which.
    #[arg(long)]
    pub offline: bool,
}

/// What `topslate make` makes.
#[derive(Copy, Clone, ValueEnum)]
pub enum MakeWhat {
    Picture,
    Voice,
    Music,
    /// Made slowly at a provider, from words and, if given, a first and a last frame.
    Video,
    /// A picture changed as the words say.
    #[value(name = "image-edit")]
    ImageEdit,
    /// A voice laid on a video.
    Lipsync,
    /// A picture or a video made larger.
    Upscale,
}

#[derive(Copy, Clone, ValueEnum)]
pub enum IfUnavailableArg {
    Stop,
    Upgrade,
    Downgrade,
}

impl From<IfUnavailableArg> for topslate_data::IfUnavailable {
    fn from(arg: IfUnavailableArg) -> topslate_data::IfUnavailable {
        match arg {
            IfUnavailableArg::Stop => topslate_data::IfUnavailable::Stop,
            IfUnavailableArg::Upgrade => topslate_data::IfUnavailable::Upgrade,
            IfUnavailableArg::Downgrade => topslate_data::IfUnavailable::Downgrade,
        }
    }
}

#[derive(Copy, Clone, ValueEnum)]
pub enum StandIn {
    Free,
    Priced,
}

#[derive(Args, Clone)]
pub struct Make {
    /// The narrator's voice. Default: the project's last choice, else Kore.
    #[arg(long)]
    pub voice: Option<String>,
    /// Language code for speech and word timings, such as `en` or `mr`.
    #[arg(long)]
    pub language: Option<String>,
    /// Picture size. Default: the project's last choice, else 2k.
    #[arg(long, value_enum)]
    pub image_size: Option<Size>,
    /// Use your own pictures from this folder instead of having them drawn: free, and each scene
    /// takes the image named for its id, its title in lower case with dashes, or its number
    /// (`2.png`, `02-hook.jpg`). Every scene needs exactly one, except a scene that plays
    /// your own clip.
    #[arg(long, value_name = "FOLDER")]
    pub pictures: Option<PathBuf>,
    /// Use your own voice recordings from this folder instead of a made voice: free. One recording
    /// (`.wav`, `.mp3`, `.m4a` or `.aac`) for each scene that has narration and is not your own clip,
    /// named like a scene's picture: its id, its title in lower case with dashes, or its number
    /// (`2.wav`, `02-hook.mp3`).
    #[arg(long, value_name = "FOLDER", conflicts_with = "voice_provider")]
    pub voices: Option<PathBuf>,
    /// Make no music track.
    #[arg(long)]
    pub no_music: bool,
    /// Make a music track again, after an earlier `--no-music`.
    #[arg(long, conflicts_with = "no_music")]
    pub music: bool,
    /// Estimate word timings from the script instead of asking a transcriber.
    #[arg(long)]
    pub no_transcribe: bool,
    /// Ask a transcriber for word timings again, after an earlier `--no-transcribe`.
    #[arg(long, conflicts_with = "no_transcribe")]
    pub transcribe: bool,
    /// When a voice does not say what the script says: `warn` reports it (the default);
    /// `block` fails the scene if a word was not heard or a number was said differently.
    #[arg(long, value_enum)]
    pub voice_check: Option<VoiceCheckArg>,
    /// Make the voices with a sidecar (a local model run as a separate program) instead of the
    /// provider's voice: free. The names are in `data/sidecars.toml` (`stand-in-voice` needs no
    /// model). Remembered by the project; `default` goes back to the provider's voice.
    #[arg(long, value_name = "NAME")]
    pub voice_provider: Option<String>,
    /// Hear the word timings with a sidecar instead of the provider's transcriber: free. The names
    /// are in `data/sidecars.toml`. Remembered by the project; `default` goes back.
    #[arg(long, value_name = "NAME")]
    pub recogniser: Option<String>,
    /// Let a sidecar use a model file that is not in the model registry (`topslate models list`), for
    /// this run only. Without it such a sidecar is refused, because the model's licence is not
    /// known here. Not remembered, and not something an agent's tools can pass.
    #[arg(long)]
    pub allow_unlisted_model: bool,
}

#[derive(Copy, Clone, ValueEnum)]
pub enum VoiceCheckArg {
    Warn,
    Block,
}

#[derive(Copy, Clone, ValueEnum)]
pub enum Size {
    #[value(name = "1k")]
    K1,
    #[value(name = "2k")]
    K2,
    #[value(name = "4k")]
    K4,
}

impl From<Size> for ImageSize {
    fn from(size: Size) -> ImageSize {
        match size {
            Size::K1 => ImageSize::K1,
            Size::K2 => ImageSize::K2,
            Size::K4 => ImageSize::K4,
        }
    }
}

#[derive(Args, Clone)]
pub struct Spend {
    /// Permission to spend up to this many dollars in this run. Without it,
    /// any run that would cost money stops and says what it would cost.
    #[arg(long, value_parser = parse_money, value_name = "DOLLARS")]
    pub approve: Option<Micros>,
    /// The most one project may spend in all.
    #[arg(long, value_parser = parse_money, default_value = "2.00", value_name = "DOLLARS")]
    pub project_cap: Micros,
    /// The most that may be spent in one day across all projects.
    #[arg(long, value_parser = parse_money, default_value = "5.00", value_name = "DOLLARS")]
    pub day_cap: Micros,
}

#[derive(Args, Clone)]
pub struct Presets {
    /// An export size to write; repeat for several. Default: landscape-1080
    /// and vertical-1080.
    #[arg(long = "preset", value_name = "NAME")]
    pub names: Vec<String>,
    /// How the captions are written: `script` (as the script is written; the default) or
    /// `hinglish` (Hindi in Roman letters, the everyday way; English words kept as written).
    /// Remembered by the project. A `hinglish.toml` in the project folder can fix any word's
    /// spelling (`[words]`, `"बारिश" = "baarish"`).
    #[arg(long, value_enum)]
    pub captions: Option<CaptionsArg>,
}

#[derive(Copy, Clone, PartialEq, Eq, ValueEnum)]
pub enum CaptionsArg {
    Script,
    Hinglish,
}

fn parse_money(text: &str) -> Result<Micros, String> {
    Micros::from_dollars(text)
        .ok_or_else(|| format!("`{text}` is not an amount in dollars, such as 1.50"))
}

#[derive(Subcommand)]
pub enum EditAction {
    /// Cut the scene playing at a time in two.
    Split {
        /// Where to cut, from the start of the video.
        #[arg(long, allow_hyphen_values = true)]
        at: String,
    },
    /// Move the end of a scene (or, with `--head`, its start); later scenes move with it.
    Trim {
        scene: String,
        /// How much longer (or, with a minus sign, shorter) the scene's end becomes. With
        /// `--head`: how much is cut off the start (a minus sign gives it back).
        #[arg(long, allow_hyphen_values = true)]
        by: String,
        /// Move the start of the scene. For a clip of footage the in point moves with it.
        #[arg(long)]
        head: bool,
    },
    /// Move the cut between a scene and the one after it; the video keeps its length.
    Roll {
        scene: String,
        /// How much later (or, with a minus sign, earlier) the cut comes.
        #[arg(long, allow_hyphen_values = true)]
        by: String,
    },
    /// Show a different part of the video in a footage scene, keeping its length.
    Slip {
        scene: String,
        /// How much later (or, with a minus sign, earlier) in the video the clip starts.
        #[arg(long, allow_hyphen_values = true)]
        by: String,
    },
    /// Remove a scene.
    Delete { scene: String },
    /// Move a scene to another place in the order.
    Move {
        scene: String,
        /// The new position, counting from 1.
        #[arg(long)]
        to: usize,
    },
}
