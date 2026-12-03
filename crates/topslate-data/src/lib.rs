//! Everything that is data rather than code: export presets now; camera
//! moves, caption style, audio levels, prompts and provider prices as the
//! crates that use them arrive.
//!
//! The files live in `data/` at the workspace root and are built into the
//! program. Each one is checked when it is loaded, so a bad file stops the
//! program at start-up with the reason instead of surfacing later as a
//! strange picture or a wrong bill.

use std::collections::BTreeMap;

mod agent;
mod anthropic;
pub mod catalog;
mod compatible;
mod footage;
mod hinglish;
mod models;
mod policy;
pub mod recipe;
mod sidecars;
pub use agent::{AgentFile, parse_agent};
pub use anthropic::{AnthropicFile, parse_anthropic};
pub use compatible::{CompatibleFile, Profile, check_base_url, parse_compatible};
pub use footage::{
    FillerList, Fillers, FootageSettings, ReframeSettings, parse_fillers, parse_footage,
};
pub use hinglish::{parse_hinglish, parse_spellings};
pub use models::{ModelEntry, ModelRegistry, parse_models};
pub use policy::{LevelInfo, PolicyFile, parse_policy};
pub use sidecars::{SidecarEntry, SidecarFile, SidecarKind, parse_sidecars};

use serde::{Deserialize, Serialize};
use topslate_core::{Aspect, Flicks, Micros};

#[derive(Debug, thiserror::Error)]
pub enum DataError {
    #[error("{file}: {reason}")]
    Invalid { file: &'static str, reason: String },
}

fn invalid(file: &'static str, reason: impl Into<String>) -> DataError {
    DataError::Invalid {
        file,
        reason: reason.into(),
    }
}

/// One export size with its bit rates.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportPreset {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub aspect: Aspect,
    /// Kilobits per second.
    pub video_kbps: u32,
    /// Kilobits per second.
    pub audio_kbps: u32,
    /// The largest file a platform takes, in bytes, when it publishes one. The export checks it.
    #[serde(default)]
    pub max_bytes: Option<u64>,
    /// Where the preset's values come from, and what the platform does not publish.
    #[serde(default)]
    pub source: Option<String>,
}

/// Where the camera looks: how far in, and which point of the picture sits
/// at the centre of the frame.
#[derive(Copy, Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct View {
    /// 1.0 means the picture just covers the frame.
    pub scale: f32,
    /// 0 to 1 from the left edge of the picture.
    pub x: f32,
    /// 0 to 1 from the top edge of the picture.
    pub y: f32,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ease {
    Linear,
    InOut,
}

/// A move from one view to another over the length of a scene.
#[derive(Copy, Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CameraMove {
    pub start: View,
    pub end: View,
    pub ease: Ease,
}

/// Camera moves by name.
#[derive(Clone, Debug)]
pub struct CameraTable {
    moves: BTreeMap<String, CameraMove>,
}

impl CameraTable {
    pub const DEFAULT: &'static str = "default";

    /// The move with this name, or the default move when there is none.
    pub fn get(&self, rig: &str) -> &CameraMove {
        self.moves
            .get(rig)
            .unwrap_or_else(|| &self.moves[CameraTable::DEFAULT])
    }

    pub fn knows(&self, rig: &str) -> bool {
        self.moves.contains_key(rig)
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.moves.keys().map(String::as_str)
    }
}

/// The part of the frame captions and callouts stay out of, as fractions of
/// the frame's height (top, bottom) or width (side).
#[derive(Copy, Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SafeZone {
    pub bottom: f32,
    pub side: f32,
    pub top: f32,
}

/// How captions and callouts look.
#[derive(Clone, Debug, PartialEq)]
pub struct CaptionStyle {
    pub family: String,
    pub weight: u16,
    /// Fraction of the frame's shorter side.
    pub size: f32,
    pub callout_size: f32,
    pub max_chars: usize,
    pub max_lines: usize,
    pub text: [u8; 3],
    pub highlight: [u8; 3],
    pub min_contrast: f32,
    pub landscape: SafeZone,
    pub vertical: SafeZone,
    /// How fast captions can be read, per script.
    pub reading: topslate_core::ReadingRates,
}

/// Levels for the sound mix.
#[derive(Clone, Debug, PartialEq)]
pub struct AudioLevels {
    pub music_millibel: i32,
    pub duck_millibel: i32,
    pub attack: Flicks,
    pub release: Flicks,
    pub ceiling_dbtp: f64,
    /// How long before and after a peak the limiter turns the sound down.
    pub limiter_window: Flicks,
    /// The most the limiter may turn a peak down, in millibels.
    pub limiter_most_millibel: i32,
    /// Room left under the ceiling for what encoding adds, in millibels.
    pub encode_margin_millibel: i32,
}

/// Limits on how a video is drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenderLimits {
    /// The most threads that draw frames at the same time.
    pub max_draw_threads: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RenderFile {
    max_draw_threads: usize,
}

pub fn parse_render(text: &str) -> Result<RenderLimits, DataError> {
    const FILE: &str = "data/render.toml";
    let file: RenderFile = toml::from_str(text).map_err(|e| invalid(FILE, e.to_string()))?;
    if !(1..=64).contains(&file.max_draw_threads) {
        return Err(invalid(FILE, "max_draw_threads must be 1 to 64"));
    }
    Ok(RenderLimits {
        max_draw_threads: file.max_draw_threads,
    })
}

/// How the free placeholder script is written (`topslate draft`, `data/home.toml`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DraftSettings {
    /// A longer idea is joined into at most this many scenes.
    pub max_scenes: usize,
    /// A sentence longer than this many words is split.
    pub max_words: usize,
    /// The pace a scene is planned for before its voice is made.
    pub words_a_minute: u32,
}

/// What the Home screen's free path does (`data/home.toml`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HomeSettings {
    pub draft: DraftSettings,
    /// The export preset of the free video made from a card on Home.
    pub free_video_preset: String,
    pub free_video_preset_vertical: String,
    /// The presets of a video made with a priced provider.
    pub paid_video_preset: String,
    pub paid_video_preset_vertical: String,
    /// What the AI writer is asked for.
    pub ai_script_scenes: u32,
    pub ai_script_seconds: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HomeFile {
    draft: DraftSettings,
    free_video: VideoPresetsFile,
    paid_video: VideoPresetsFile,
    ai_script: AiScriptFile,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VideoPresetsFile {
    preset: String,
    preset_vertical: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AiScriptFile {
    scenes: u32,
    seconds: u32,
}

/// Reads `data/home.toml`. The preset is checked against the presets by [`load`].
pub fn parse_home(text: &str) -> Result<HomeSettings, DataError> {
    const FILE: &str = "data/home.toml";
    let file: HomeFile = toml::from_str(text).map_err(|e| invalid(FILE, e.to_string()))?;
    let d = &file.draft;
    if !(1..=60).contains(&d.max_scenes) {
        return Err(invalid(FILE, "draft.max_scenes must be 1 to 60"));
    }
    if !(3..=200).contains(&d.max_words) {
        return Err(invalid(FILE, "draft.max_words must be 3 to 200"));
    }
    if !(60..=400).contains(&d.words_a_minute) {
        return Err(invalid(FILE, "draft.words_a_minute must be 60 to 400"));
    }
    if !(1..=60).contains(&file.ai_script.scenes) || !(10..=3600).contains(&file.ai_script.seconds)
    {
        return Err(invalid(
            FILE,
            "ai_script.scenes must be 1 to 60 and ai_script.seconds 10 to 3600",
        ));
    }
    Ok(HomeSettings {
        draft: file.draft,
        free_video_preset: file.free_video.preset,
        free_video_preset_vertical: file.free_video.preset_vertical,
        paid_video_preset: file.paid_video.preset,
        paid_video_preset_vertical: file.paid_video.preset_vertical,
        ai_script_scenes: file.ai_script.scenes,
        ai_script_seconds: file.ai_script.seconds,
    })
}

/// One provider's models, prices and limits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderFile {
    pub name: String,
    /// The only host calls to this provider may go to.
    pub host: String,
    /// When the prices were last read from the provider's own pages.
    pub read_on: String,
    pub grounding_per_request: Micros,
    /// The most calls to one model that may run at once.
    pub max_at_once: u32,
    pub image: ImageModel,
    pub speech: SpeechModel,
    pub transcribe: TranscribeModel,
    pub music: MusicModel,
    pub text: TextModel,
    /// Other models the text work may use instead of `text`, chosen by name.
    pub text_alternatives: Vec<TextModel>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageModel {
    pub model: String,
    /// The picture sizes this model offers, smallest first.
    pub sizes: Vec<String>,
    /// A word in this kind of model's name (image, tts, transcribe, lyria): how to find others like it in a provider's list.
    pub family: String,
    pub price_1k: Micros,
    pub price_2k: Micros,
    pub price_4k: Micros,
    pub seconds: u32,
    /// Calls a minute the provider allows for this model; 0 when not known.
    pub requests_per_minute: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpeechModel {
    pub model: String,
    /// A word in this kind of model's name (image, tts, transcribe, lyria): how to find others like it in a provider's list.
    pub family: String,
    /// Languages this voice model has been tried with. Others may work; they have not been checked.
    pub tested_languages: Vec<String>,
    pub price_per_10s: Micros,
    pub words_per_minute: u32,
    pub seconds: u32,
    /// Calls a minute the provider allows for this model; 0 when not known.
    pub requests_per_minute: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TranscribeModel {
    pub model: String,
    /// A word in this kind of model's name (image, tts, transcribe, lyria): how to find others like it in a provider's list.
    pub family: String,
    pub price_per_minute: Micros,
    pub max_timed_minutes: u32,
    pub seconds: u32,
    /// Calls a minute the provider allows for this model; 0 when not known.
    pub requests_per_minute: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MusicModel {
    pub model: String,
    /// A word in this kind of model's name (image, tts, transcribe, lyria): how to find others like it in a provider's list.
    pub family: String,
    pub price_per_track: Micros,
    pub seconds: u32,
    /// Calls a minute the provider allows for this model; 0 when not known.
    pub requests_per_minute: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextModel {
    pub model: String,
    pub price_in_per_million: Micros,
    pub price_out_per_million: Micros,
    pub seconds: u32,
    /// Calls a minute the provider allows for this model; 0 when not known.
    pub requests_per_minute: u32,
    /// How many tokens one research answer is assumed to hold, thinking included, when a price is
    /// estimated. A model that thinks more needs a bigger number: an estimate must not be low.
    pub research_output_tokens: u32,
    /// The same for the script that follows research.
    pub script_output_tokens: u32,
}

/// A prompt with `{name}` placeholders, and the version recorded with every
/// call made from it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PromptTemplate {
    pub version: String,
    pub text: String,
}

impl PromptTemplate {
    /// Fills the placeholders. The values are plain text; braces in them are
    /// left alone.
    pub fn fill(&self, values: &[(&str, &str)]) -> String {
        let mut out = String::with_capacity(self.text.len() * 2);
        let mut rest = self.text.as_str();
        while let Some(open) = rest.find('{') {
            out.push_str(&rest[..open]);
            let after = &rest[open + 1..];
            match after.find('}').map(|close| (&after[..close], close)) {
                Some((name, close)) if values.iter().any(|(n, _)| *n == name) => {
                    let value = values
                        .iter()
                        .find(|(n, _)| *n == name)
                        .map_or("", |(_, v)| v);
                    out.push_str(value);
                    rest = &after[close + 1..];
                }
                _ => {
                    out.push('{');
                    rest = after;
                }
            }
        }
        out.push_str(rest);
        out
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prompts {
    pub image: PromptTemplate,
    pub music: PromptTemplate,
    pub research: PromptTemplate,
    pub storyboard: PromptTemplate,
    pub agent: PromptTemplate,
    pub chat: PromptTemplate,
    /// How the local Indic voice is asked to sound (`{speaker}` is the model's speaker).
    pub parler: PromptTemplate,
    /// Choosing the best moments of a talk (`topslate highlights`).
    pub highlights: PromptTemplate,
}

pub const IMAGE_PLACEHOLDERS: [&str; 5] = ["thesis", "title", "narration", "style", "camera"];
pub const AGENT_PLACEHOLDERS: [&str; 2] = ["level", "level_meaning"];
pub const CHAT_PLACEHOLDERS: [&str; 1] = ["project"];
pub const PARLER_PLACEHOLDERS: [&str; 1] = ["speaker"];
pub const HIGHLIGHT_PLACEHOLDERS: [&str; 5] =
    ["count", "min_seconds", "max_seconds", "shape", "transcript"];
pub const MUSIC_PLACEHOLDERS: [&str; 2] = ["title", "thesis"];
pub const RESEARCH_PLACEHOLDERS: [&str; 2] = ["topic", "thesis"];
pub const STORYBOARD_PLACEHOLDERS: [&str; 8] = [
    "title",
    "topic",
    "thesis",
    "research",
    "scenes",
    "seconds_each",
    "words_each",
    "cameras",
];

/// Checks that a template uses only the placeholders it will be given.
pub fn parse_prompt(
    file: &'static str,
    version: &str,
    text: &str,
    allowed: &[&str],
) -> Result<PromptTemplate, DataError> {
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        let close = after
            .find('}')
            .ok_or_else(|| invalid(file, "a `{` is never closed"))?;
        let name = &after[..close];
        if !allowed.contains(&name) {
            return Err(invalid(
                file,
                format!(
                    "`{{{name}}}` is not filled in; use one of {}",
                    allowed.join(", ")
                ),
            ));
        }
        rest = &after[close + 1..];
    }
    if text.trim().is_empty() {
        return Err(invalid(file, "the prompt is empty"));
    }
    Ok(PromptTemplate {
        version: version.to_string(),
        text: text.trim_end().to_string(),
    })
}

/// All the built-in data, loaded and checked.
#[derive(Clone, Debug)]
pub struct Data {
    pub presets: Vec<ExportPreset>,
    pub cameras: CameraTable,
    pub captions: CaptionStyle,
    pub audio: AudioLevels,
    pub render: RenderLimits,
    pub gemini: ProviderFile,
    pub compatible: CompatibleFile,
    pub anthropic: AnthropicFile,
    pub policy: PolicyFile,
    pub agent: AgentFile,
    pub sidecars: SidecarFile,
    pub models: ModelRegistry,
    /// How Hindi is written in Roman letters for Hinglish captions.
    pub hinglish: topslate_core::hinglish::RomanTable,
    /// How `topslate cut` cuts, and the filler words.
    pub fillers: Fillers,
    /// How the words of the creator's own videos are heard.
    pub footage: FootageSettings,
    /// What the Home screen's free path does.
    pub home: HomeSettings,
    /// The model-entry files (`data/catalog/*.toml`), read and checked.
    pub catalog: Vec<catalog::ModelEntry>,
    pub prompts: Prompts,
}

impl Data {
    pub fn preset(&self, name: &str) -> Option<&ExportPreset> {
        self.presets.iter().find(|p| p.name == name)
    }
}

/// Loads the data built into the program.
pub fn load() -> Result<Data, DataError> {
    let data = Data {
        presets: parse_presets(include_str!("../../../data/presets.toml"))?,
        cameras: parse_cameras(include_str!("../../../data/cameras.toml"))?,
        captions: parse_captions(include_str!("../../../data/captions.toml"))?,
        audio: parse_audio(include_str!("../../../data/audio.toml"))?,
        render: parse_render(include_str!("../../../data/render.toml"))?,
        gemini: parse_provider(include_str!("../../../data/providers/gemini.toml"))?,
        compatible: parse_compatible(include_str!(
            "../../../data/providers/openai-compatible.toml"
        ))?,
        anthropic: parse_anthropic(include_str!("../../../data/providers/anthropic.toml"))?,
        policy: parse_policy(include_str!("../../../data/policy.toml"))?,
        agent: parse_agent(include_str!("../../../data/agent.toml"))?,
        sidecars: parse_sidecars(include_str!("../../../data/sidecars.toml"))?,
        models: parse_models(include_str!("../../../data/models.toml"))?,
        hinglish: parse_hinglish(include_str!("../../../data/hinglish.toml"))?,
        fillers: parse_fillers(include_str!("../../../data/fillers.toml"))?,
        footage: parse_footage(include_str!("../../../data/footage.toml"))?,
        home: parse_home(include_str!("../../../data/home.toml"))?,
        catalog: catalog::load_catalog()?,
        prompts: Prompts {
            image: parse_prompt(
                // v2 leaves the camera move out of the picture prompt: the move is drawn by
                // the renderer, so changing it must not buy a new picture. v1 stays in the
                // repository as the record of what earlier pictures were made from.
                "data/prompts/image.v2.txt",
                "image.v2",
                include_str!("../../../data/prompts/image.v2.txt"),
                &IMAGE_PLACEHOLDERS,
            )?,
            music: parse_prompt(
                "data/prompts/music.v1.txt",
                "music.v1",
                include_str!("../../../data/prompts/music.v1.txt"),
                &MUSIC_PLACEHOLDERS,
            )?,
            research: parse_prompt(
                "data/prompts/research.v1.txt",
                "research.v1",
                include_str!("../../../data/prompts/research.v1.txt"),
                &RESEARCH_PLACEHOLDERS,
            )?,
            storyboard: parse_prompt(
                "data/prompts/storyboard.v2.txt",
                "storyboard.v2",
                include_str!("../../../data/prompts/storyboard.v2.txt"),
                &STORYBOARD_PLACEHOLDERS,
            )?,
            agent: parse_prompt(
                "data/prompts/agent.v1.txt",
                "agent.v1",
                include_str!("../../../data/prompts/agent.v1.txt"),
                &AGENT_PLACEHOLDERS,
            )?,
            chat: parse_prompt(
                "data/prompts/chat.v1.txt",
                "chat.v1",
                include_str!("../../../data/prompts/chat.v1.txt"),
                &CHAT_PLACEHOLDERS,
            )?,
            parler: parse_prompt(
                "data/prompts/parler-voice.v1.txt",
                "parler-voice.v1",
                include_str!("../../../data/prompts/parler-voice.v1.txt"),
                &PARLER_PLACEHOLDERS,
            )?,
            highlights: parse_prompt(
                "data/prompts/highlights.v1.txt",
                "highlights.v1",
                include_str!("../../../data/prompts/highlights.v1.txt"),
                &HIGHLIGHT_PLACEHOLDERS,
            )?,
        },
    };
    // Every preset Home names must be one the program has.
    for name in [
        &data.home.free_video_preset,
        &data.home.free_video_preset_vertical,
        &data.home.paid_video_preset,
        &data.home.paid_video_preset_vertical,
    ] {
        if data.preset(name).is_none() {
            return Err(invalid(
                "data/home.toml",
                format!("the preset `{name}` is not in data/presets.toml"),
            ));
        }
    }
    Ok(data)
}

pub fn parse_provider(text: &str) -> Result<ProviderFile, DataError> {
    const FILE: &str = "data/providers/*.toml";
    let table: toml::Table = text
        .parse()
        .map_err(|e: toml::de::Error| invalid(FILE, e.to_string()))?;
    let section = |name: &str| -> Result<&toml::Table, DataError> {
        table
            .get(name)
            .and_then(toml::Value::as_table)
            .ok_or_else(|| invalid(FILE, format!("the [{name}] section is missing")))
    };
    let text_of = |t: &toml::Table, key: &str| -> Result<String, DataError> {
        t.get(key)
            .and_then(toml::Value::as_str)
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_string)
            .ok_or_else(|| invalid(FILE, format!("`{key}` must be a non-empty text value")))
    };
    let price = |t: &toml::Table, key: &str| -> Result<Micros, DataError> {
        let raw = text_of(t, key)?;
        Micros::from_dollars(&raw).ok_or_else(|| {
            invalid(
                FILE,
                format!("`{key}` = \"{raw}\" is not a price in dollars (never negative)"),
            )
        })
    };
    let count = |t: &toml::Table, key: &str| -> Result<u32, DataError> {
        t.get(key)
            .and_then(toml::Value::as_integer)
            .and_then(|n| u32::try_from(n).ok())
            .filter(|n| *n > 0)
            .ok_or_else(|| invalid(FILE, format!("`{key}` must be a whole number above zero")))
    };
    let per_minute = |t: &toml::Table| -> Result<u32, DataError> {
        t.get("requests_per_minute")
            .and_then(toml::Value::as_integer)
            .and_then(|n| u32::try_from(n).ok())
            .ok_or_else(|| {
                invalid(
                    FILE,
                    "`requests_per_minute` must be a whole number, 0 when it is not known"
                        .to_string(),
                )
            })
    };
    let (image, speech, transcribe, music, text_model) = (
        section("image")?,
        section("speech")?,
        section("transcribe")?,
        section("music")?,
        section("text")?,
    );
    // An optional whole number of tokens; when given it must be 1 to 200,000.
    let tokens = |t: &toml::Table, key: &str, usual: u32| -> Result<u32, DataError> {
        match t.get(key) {
            None => Ok(usual),
            Some(value) => value
                .as_integer()
                .and_then(|n| u32::try_from(n).ok())
                .filter(|n| (1..=200_000).contains(n))
                .ok_or_else(|| {
                    invalid(
                        FILE,
                        format!("`{key}` must be a whole number from 1 to 200000"),
                    )
                }),
        }
    };
    let family = |t: &toml::Table| -> Result<String, DataError> {
        t.get("family")
            .and_then(toml::Value::as_str)
            .map(str::trim)
            .filter(|f| !f.is_empty())
            .map(String::from)
            .ok_or_else(|| invalid(FILE, "each model needs a non-empty `family`".to_string()))
    };
    let strings = |t: &toml::Table, key: &str| -> Vec<String> {
        t.get(key)
            .and_then(toml::Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(String::from))
            .collect()
    };
    let text_model_of = |t: &toml::Table| -> Result<TextModel, DataError> {
        Ok(TextModel {
            model: text_of(t, "model")?,
            price_in_per_million: price(t, "price_in_per_million")?,
            price_out_per_million: price(t, "price_out_per_million")?,
            seconds: count(t, "seconds")?,
            requests_per_minute: per_minute(t)?,
            research_output_tokens: tokens(t, "research_output_tokens", 2_000)?,
            script_output_tokens: tokens(t, "script_output_tokens", 4_000)?,
        })
    };
    let mut text_alternatives: Vec<TextModel> = Vec::new();
    for entry in table
        .get("text_alternative")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
    {
        let entry = entry.as_table().ok_or_else(|| {
            invalid(
                FILE,
                "each [[text_alternative]] must be a table".to_string(),
            )
        })?;
        let model = text_model_of(entry)?;
        let usual = text_of(text_model, "model")?;
        if model.model == usual || text_alternatives.iter().any(|m| m.model == model.model) {
            return Err(invalid(
                FILE,
                format!("the text model `{}` is listed twice", model.model),
            ));
        }
        text_alternatives.push(model);
    }
    Ok(ProviderFile {
        name: text_of(&table, "name")?,
        host: text_of(&table, "host")?,
        read_on: text_of(&table, "read_on")?,
        grounding_per_request: price(&table, "grounding_per_request")?,
        max_at_once: count(&table, "max_at_once")?,
        image: ImageModel {
            model: text_of(image, "model")?,
            sizes: strings(image, "sizes"),
            family: family(image)?,
            price_1k: price(image, "price_1k")?,
            price_2k: price(image, "price_2k")?,
            price_4k: price(image, "price_4k")?,
            seconds: count(image, "seconds")?,
            requests_per_minute: per_minute(image)?,
        },
        speech: SpeechModel {
            model: text_of(speech, "model")?,
            family: family(speech)?,
            tested_languages: strings(speech, "tested_languages"),
            price_per_10s: price(speech, "price_per_10s")?,
            words_per_minute: count(speech, "words_per_minute")?,
            seconds: count(speech, "seconds")?,
            requests_per_minute: per_minute(speech)?,
        },
        transcribe: TranscribeModel {
            model: text_of(transcribe, "model")?,
            family: family(transcribe)?,
            price_per_minute: price(transcribe, "price_per_minute")?,
            max_timed_minutes: count(transcribe, "max_timed_minutes")?,
            seconds: count(transcribe, "seconds")?,
            requests_per_minute: per_minute(transcribe)?,
        },
        music: MusicModel {
            model: text_of(music, "model")?,
            family: family(music)?,
            price_per_track: price(music, "price_per_track")?,
            seconds: count(music, "seconds")?,
            requests_per_minute: per_minute(music)?,
        },
        text: text_model_of(text_model)?,
        text_alternatives,
    })
}

/// What to do when a model or size that was asked for is not offered.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum IfUnavailable {
    /// Refuse and say what is offered.
    #[default]
    Stop,
    /// Use the nearest one that is better (larger, or costing more).
    Upgrade,
    /// Use the nearest one that is lesser (smaller, or costing less).
    Downgrade,
}

/// A model or size used instead of the one asked for, with the price effect for a model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Substitution {
    pub asked: String,
    pub used: String,
    /// Price per million tokens (in, out) of the one asked for and the one used; for text only.
    pub prices: Option<((Micros, Micros), (Micros, Micros))>,
}

impl ProviderFile {
    /// What to use when `asked` is not among the models the provider `listed`, by `policy`.
    /// `Ok(None)` when it is listed (nothing to do). Models are ordered by what they cost to write
    /// (the price per million tokens out, then in), because that is the one measure the data file
    /// holds for every text model; upgrade takes the nearest one that costs the same or more,
    /// downgrade the nearest that costs the same or less, and a tie goes to the one that comes
    /// first in the data file. A model the data file has no price for cannot be placed, so no
    /// policy replaces it, and neither can a policy replace one when no model is left on its side.
    pub fn substitute_text_model(
        &self,
        asked: &str,
        listed: &[String],
        policy: IfUnavailable,
    ) -> Result<Option<Substitution>, String> {
        if listed.iter().any(|m| m == asked) {
            return Ok(None);
        }
        let all: Vec<&TextModel> = std::iter::once(&self.text)
            .chain(&self.text_alternatives)
            .collect();
        let key = |m: &TextModel| (m.price_out_per_million, m.price_in_per_million);
        let offered: Vec<&TextModel> = all
            .iter()
            .copied()
            .filter(|m| m.model != asked && listed.contains(&m.model))
            .collect();
        let names = if offered.is_empty() {
            "no model this program has a price for".to_string()
        } else {
            offered
                .iter()
                .map(|m| m.model.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        };
        let Some(wanted) = all.iter().copied().find(|m| m.model == asked) else {
            return Err(format!(
                "the text model `{asked}` has no price in the data file, so no other can stand in for it; models with a price that the provider offers: {names}"
            ));
        };
        let nearest = match policy {
            IfUnavailable::Stop => None,
            // The smallest key at or above, the first in data order on a tie.
            IfUnavailable::Upgrade => offered
                .iter()
                .copied()
                .filter(|m| key(m) >= key(wanted))
                .min_by_key(|m| key(m)),
            // The largest key at or below; `max_by_key` keeps the last on a tie, so walk reversed.
            IfUnavailable::Downgrade => offered
                .iter()
                .rev()
                .copied()
                .filter(|m| key(m) <= key(wanted))
                .max_by_key(|m| key(m)),
        };
        match (policy, nearest) {
            (IfUnavailable::Stop, _) => Err(format!(
                "the text model `{asked}` is not offered by the provider; offered: {names}; choose one with --text-model, or allow a substitute with --if-unavailable upgrade or downgrade"
            )),
            (_, None) => Err(format!(
                "the text model `{asked}` is not offered by the provider, and there is no model to {} to; offered: {names}",
                if policy == IfUnavailable::Upgrade {
                    "upgrade"
                } else {
                    "downgrade"
                },
            )),
            (_, Some(used)) => Ok(Some(Substitution {
                asked: asked.to_string(),
                used: used.model.clone(),
                prices: Some((
                    (wanted.price_in_per_million, wanted.price_out_per_million),
                    (used.price_in_per_million, used.price_out_per_million),
                )),
            })),
        }
    }

    /// The same for a picture size: `asked` is one of `1k`, `2k`, `4k`; the sizes the model offers
    /// are in the data file. Upgrade is the next larger one offered, downgrade the next smaller.
    pub fn substitute_image_size(
        &self,
        asked: &str,
        policy: IfUnavailable,
    ) -> Result<Option<Substitution>, String> {
        const ORDER: [&str; 3] = ["1k", "2k", "4k"];
        let offered = &self.image.sizes;
        if offered.iter().any(|s| s == asked) {
            return Ok(None);
        }
        let list = offered.join(", ");
        let Some(rank) = ORDER.iter().position(|s| *s == asked) else {
            return Err(format!(
                "`{asked}` is not a picture size this program knows (1k, 2k, 4k)"
            ));
        };
        let rank_of = |s: &String| ORDER.iter().position(|o| o == s);
        let used = match policy {
            IfUnavailable::Stop => None,
            IfUnavailable::Upgrade => offered
                .iter()
                .filter(|s| rank_of(s).is_some_and(|r| r > rank))
                .min_by_key(|s| rank_of(s)),
            IfUnavailable::Downgrade => offered
                .iter()
                .filter(|s| rank_of(s).is_some_and(|r| r < rank))
                .max_by_key(|s| rank_of(s)),
        };
        match (policy, used) {
            (IfUnavailable::Stop, _) => Err(format!(
                "the picture size `{asked}` is not offered; offered: {list}; choose one with --image-size, or allow a substitute with --if-unavailable upgrade or downgrade"
            )),
            (_, None) => Err(format!(
                "the picture size `{asked}` is not offered, and there is no size to {} to; offered: {list}",
                if policy == IfUnavailable::Upgrade {
                    "upgrade"
                } else {
                    "downgrade"
                },
            )),
            (_, Some(used)) => Ok(Some(Substitution {
                asked: asked.to_string(),
                used: used.clone(),
                prices: None,
            })),
        }
    }

    /// This file with the text model replaced by `name`: the usual one or one of the alternatives.
    pub fn with_text_model(&self, name: &str) -> Option<ProviderFile> {
        let chosen = std::iter::once(&self.text)
            .chain(&self.text_alternatives)
            .find(|m| m.model == name)?
            .clone();
        let mut file = self.clone();
        file.text = chosen;
        Some(file)
    }

    /// Every model name the text work may use, the usual one first.
    pub fn text_model_names(&self) -> Vec<String> {
        std::iter::once(&self.text)
            .chain(&self.text_alternatives)
            .map(|m| m.model.clone())
            .collect()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AudioFile {
    music_millibel: i32,
    duck_millibel: i32,
    attack_ms: i64,
    release_ms: i64,
    ceiling_dbtp: f64,
    limiter_window_ms: i64,
    limiter_most_millibel: i32,
    encode_margin_millibel: i32,
}

pub fn parse_audio(text: &str) -> Result<AudioLevels, DataError> {
    const FILE: &str = "data/audio.toml";
    let file: AudioFile = toml::from_str(text).map_err(|e| invalid(FILE, e.to_string()))?;
    if !(-6_000..=0).contains(&file.music_millibel) || !(-6_000..=0).contains(&file.duck_millibel) {
        return Err(invalid(
            FILE,
            "levels must be between -6000 and 0 millibels",
        ));
    }
    if !(0..=5_000).contains(&file.attack_ms) || !(0..=5_000).contains(&file.release_ms) {
        return Err(invalid(FILE, "attack and release must be 0 to 5000 ms"));
    }
    if !(-12.0..=0.0).contains(&file.ceiling_dbtp) {
        return Err(invalid(FILE, "ceiling_dbtp must be between -12 and 0"));
    }
    if !(1..=50).contains(&file.limiter_window_ms) {
        return Err(invalid(FILE, "limiter_window_ms must be 1 to 50 ms"));
    }
    if !(0..=2_000).contains(&file.limiter_most_millibel)
        || !(0..=300).contains(&file.encode_margin_millibel)
    {
        return Err(invalid(
            FILE,
            "limiter_most_millibel must be 0 to 2000 and encode_margin_millibel 0 to 300",
        ));
    }
    Ok(AudioLevels {
        music_millibel: file.music_millibel,
        duck_millibel: file.duck_millibel,
        attack: Flicks::from_millis(file.attack_ms),
        release: Flicks::from_millis(file.release_ms),
        ceiling_dbtp: file.ceiling_dbtp,
        limiter_window: Flicks::from_millis(file.limiter_window_ms),
        limiter_most_millibel: file.limiter_most_millibel,
        encode_margin_millibel: file.encode_margin_millibel,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CaptionsFile {
    family: String,
    weight: u16,
    size: f32,
    callout_size: f32,
    max_chars: usize,
    max_lines: usize,
    text: String,
    highlight: String,
    min_contrast: f32,
    landscape: SafeZone,
    vertical: SafeZone,
    reading: toml::Table,
}

/// The `[reading]` part of the captions file: a speed per script, the callout's time and the floor.
fn parse_reading(table: &toml::Table) -> Result<topslate_core::ReadingRates, DataError> {
    use topslate_core::Script;
    const FILE: &str = "data/captions.toml";
    let number = |key: &str| {
        table
            .get(key)
            .and_then(|v| v.as_float().or_else(|| v.as_integer().map(|n| n as f64)))
    };
    let mut latin = None;
    let mut others = Vec::new();
    let (mut callout, mut floor) = (None, None);
    for key in table.keys() {
        let value = number(key);
        match key.as_str() {
            "callout_seconds" => {
                callout = Some(value.filter(|s| (0.0..=10.0).contains(s)).ok_or_else(|| {
                    invalid(FILE, "reading: callout_seconds must be from 0 to 10")
                })?)
            }
            "floor_seconds" => {
                floor =
                    Some(value.filter(|s| (0.0..=10.0).contains(s)).ok_or_else(|| {
                        invalid(FILE, "reading: floor_seconds must be from 0 to 10")
                    })?)
            }
            name => {
                let script = Script::from_name(name).ok_or_else(|| {
                    invalid(
                        FILE,
                        format!("reading: `{name}` is not a script this program knows"),
                    )
                })?;
                let rate = value.filter(|r| (5.0..=60.0).contains(r)).ok_or_else(|| {
                    invalid(
                        FILE,
                        format!("reading: {name} must be from 5 to 60 characters a second"),
                    )
                })?;
                if script == Script::Latin {
                    latin = Some(rate);
                } else {
                    others.push((script, rate));
                }
            }
        }
    }
    // In the order of `Script::ALL`, not the file's, so the same file always reads the same.
    others.sort_by_key(|(script, _)| Script::ALL.iter().position(|s| s == script));
    let millis = |seconds: f64| (seconds * 1_000.0).round() as i64;
    Ok(topslate_core::ReadingRates {
        latin: latin.ok_or_else(|| invalid(FILE, "reading: `latin` must be given"))?,
        others,
        callout_ms: millis(
            callout.ok_or_else(|| invalid(FILE, "reading: callout_seconds must be given"))?,
        ),
        floor_ms: millis(
            floor.ok_or_else(|| invalid(FILE, "reading: floor_seconds must be given"))?,
        ),
    })
}

/// Reads a colour written as `#RRGGBB`.
pub fn parse_colour(text: &str) -> Option<[u8; 3]> {
    let hex = text.strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

pub fn parse_captions(text: &str) -> Result<CaptionStyle, DataError> {
    const FILE: &str = "data/captions.toml";
    let file: CaptionsFile = toml::from_str(text).map_err(|e| invalid(FILE, e.to_string()))?;
    let colour = |name: &str, value: &str| {
        parse_colour(value).ok_or_else(|| invalid(FILE, format!("{name} must look like #RRGGBB")))
    };
    let text = colour("text", &file.text)?;
    let highlight = colour("highlight", &file.highlight)?;
    if !(0.01..=0.2).contains(&file.size) || !(0.01..=0.2).contains(&file.callout_size) {
        return Err(invalid(FILE, "sizes must be between 0.01 and 0.2"));
    }
    if file.max_chars < 8 || file.max_lines == 0 || file.max_lines > 4 {
        return Err(invalid(
            FILE,
            "max_chars must be at least 8 and max_lines 1 to 4",
        ));
    }
    if !(1.0..=21.0).contains(&file.min_contrast) {
        return Err(invalid(FILE, "min_contrast must be between 1 and 21"));
    }
    if !(100..=900).contains(&file.weight) {
        return Err(invalid(FILE, "weight must be between 100 and 900"));
    }
    for (name, zone) in [("landscape", file.landscape), ("vertical", file.vertical)] {
        let ok = |v: f32| (0.0..0.4).contains(&v);
        if !ok(zone.bottom) || !ok(zone.side) || !ok(zone.top) {
            return Err(invalid(
                FILE,
                format!("{name}: safe zone values must be from 0 to 0.4"),
            ));
        }
    }
    Ok(CaptionStyle {
        family: file.family,
        weight: file.weight,
        size: file.size,
        callout_size: file.callout_size,
        max_chars: file.max_chars,
        max_lines: file.max_lines,
        text,
        highlight,
        min_contrast: file.min_contrast,
        landscape: file.landscape,
        vertical: file.vertical,
        reading: parse_reading(&file.reading)?,
    })
}

pub fn parse_cameras(text: &str) -> Result<CameraTable, DataError> {
    const FILE: &str = "data/cameras.toml";
    let moves: BTreeMap<String, CameraMove> =
        toml::from_str(text).map_err(|e| invalid(FILE, e.to_string()))?;
    if !moves.contains_key(CameraTable::DEFAULT) {
        return Err(invalid(FILE, "there must be a move called `default`"));
    }
    for (name, camera) in &moves {
        for view in [camera.start, camera.end] {
            if !(1.0..=8.0).contains(&view.scale) {
                return Err(invalid(
                    FILE,
                    format!("`{name}`: scale must be between 1 and 8"),
                ));
            }
            if !(0.0..=1.0).contains(&view.x) || !(0.0..=1.0).contains(&view.y) {
                return Err(invalid(
                    FILE,
                    format!("`{name}`: x and y must be between 0 and 1"),
                ));
            }
        }
    }
    Ok(CameraTable { moves })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PresetsFile {
    #[serde(default)]
    preset: Vec<ExportPreset>,
}

pub fn parse_presets(text: &str) -> Result<Vec<ExportPreset>, DataError> {
    const FILE: &str = "data/presets.toml";
    let file: PresetsFile = toml::from_str(text).map_err(|e| invalid(FILE, e.to_string()))?;
    if file.preset.is_empty() {
        return Err(invalid(FILE, "no presets"));
    }
    for (i, preset) in file.preset.iter().enumerate() {
        let name = &preset.name;
        if name.trim().is_empty() {
            return Err(invalid(FILE, "a preset has no name"));
        }
        if file.preset[..i].iter().any(|other| &other.name == name) {
            return Err(invalid(FILE, format!("`{name}` appears twice")));
        }
        if preset.width < 2 || preset.height < 2 {
            return Err(invalid(FILE, format!("`{name}` is too small")));
        }
        if preset.max_bytes == Some(0) {
            return Err(invalid(
                FILE,
                format!("`{name}`: max_bytes must be above 0 when it is given"),
            ));
        }
        if preset.width % 2 != 0 || preset.height % 2 != 0 {
            return Err(invalid(
                FILE,
                format!("`{name}` must have an even width and height"),
            ));
        }
        if (preset.aspect == Aspect::Vertical) != (preset.height > preset.width) {
            return Err(invalid(
                FILE,
                format!("`{name}`: the width and height do not match its shape"),
            ));
        }
        if preset.video_kbps == 0 || preset.audio_kbps == 0 {
            return Err(invalid(
                FILE,
                format!("`{name}` needs bit rates above zero"),
            ));
        }
    }
    Ok(file.preset)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_home_file_loads_and_its_limits_are_checked() {
        let home = super::load().unwrap().home;
        assert!(home.draft.max_scenes >= 1);
        let good = include_str!("../../../data/home.toml");
        assert!(super::parse_home(good).is_ok());
        for (from, to) in [
            ("max_scenes = 8", "max_scenes = 0"),
            ("max_words = 24", "max_words = 1"),
            ("words_a_minute = 150", "words_a_minute = 5"),
        ] {
            assert!(good.contains(from), "{from}");
            let bad = good.replace(from, to);
            assert!(super::parse_home(&bad).is_err(), "{to} should be refused");
        }
        assert!(super::parse_home(&format!("{good}\nsurprise = 1\n")).is_err());
    }

    use super::*;
    use topslate_core::Aspect;

    #[test]
    fn presets_load_and_have_even_sizes() {
        let data = load().unwrap();
        let names: Vec<&str> = data.presets.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "landscape-1080",
                "landscape-2160",
                "vertical-1080",
                "draft-360",
                "draft-360-vertical",
                "moj-vertical",
                "sharechat-vertical"
            ]
        );
        for preset in &data.presets {
            assert!(
                preset.width % 2 == 0 && preset.height % 2 == 0,
                "{}",
                preset.name
            );
            assert_eq!(
                preset.aspect == Aspect::Vertical,
                preset.height > preset.width,
                "{}",
                preset.name
            );
        }
        let full = data.preset("landscape-1080").unwrap();
        assert_eq!(
            (full.width, full.height, full.video_kbps),
            (1920, 1080, 8000)
        );
        assert!(data.preset("nope").is_none());
    }

    #[test]
    fn camera_moves_load_and_unknown_names_fall_back_to_the_default() {
        let cameras = load().unwrap().cameras;
        for name in [
            "default",
            "low_angle_24mm",
            "closeup_85mm",
            "ots_50mm",
            "push_in_35mm",
        ] {
            assert!(cameras.knows(name), "{name}");
        }
        assert!(!cameras.knows("crane_over_the_moon"));
        assert_eq!(cameras.get("crane_over_the_moon"), cameras.get("default"));
        let push = cameras.get("push_in_35mm");
        assert!(push.end.scale > push.start.scale);
        assert_eq!(push.ease, Ease::InOut);
    }

    #[test]
    fn a_bad_cameras_file_is_refused_with_the_reason() {
        let view = |scale: &str| format!("{{ scale = {scale}, x = 0.5, y = 0.5 }}");
        let entry = |name: &str, scale: &str| {
            format!(
                "[{name}]\nstart = {}\nend = {}\nease = \"linear\"\n",
                view(scale),
                view("1.0")
            )
        };
        assert!(parse_cameras(&entry("default", "1.0")).is_ok());
        let no_default = parse_cameras(&entry("wide", "1.0"))
            .unwrap_err()
            .to_string();
        assert!(no_default.contains("default"), "{no_default}");
        let too_wide = parse_cameras(&entry("default", "0.5"))
            .unwrap_err()
            .to_string();
        assert!(too_wide.contains("scale"), "{too_wide}");
        let off = "[default]\nstart = { scale = 1.0, x = 1.5, y = 0.5 }\nend = { scale = 1.0, x = 0.5, y = 0.5 }\nease = \"linear\"\n";
        assert!(
            parse_cameras(off)
                .unwrap_err()
                .to_string()
                .contains("between 0 and 1")
        );
        assert!(parse_cameras(&entry("default", "nan")).is_err());
    }

    #[test]
    fn the_caption_style_loads() {
        let style = load().unwrap().captions;
        assert_eq!(style.text, [255, 255, 255]);
        assert_eq!(style.highlight, [0xFB, 0xBF, 0x24]);
        assert_eq!(style.max_chars, 32);
        assert!(style.vertical.bottom > style.landscape.bottom);
        assert_eq!(parse_colour("#0a0B0c"), Some([10, 11, 12]));
        assert_eq!(parse_colour("0a0b0c"), None);
        assert_eq!(parse_colour("#12345"), None);
        assert_eq!(parse_colour("#12345g"), None);
        let bad = include_str!("../../../data/captions.toml").replace("#FBBF24", "yellow");
        assert!(
            parse_captions(&bad)
                .unwrap_err()
                .to_string()
                .contains("#RRGGBB")
        );
    }

    #[test]
    fn reading_speeds_are_data_one_per_script_and_bad_ones_are_refused() {
        use topslate_core::{ReadingRates, Script};
        let reading = load().unwrap().captions.reading;
        // Devanagari calibrated by the owner (F10): 15 a second; Latin keeps 23.5.
        assert_eq!(reading.latin, 23.5);
        assert_eq!(reading.others, vec![(Script::Devanagari, 15.0)]);
        assert_eq!((reading.callout_ms, reading.floor_ms), (450, 1_800));
        assert_eq!(
            ReadingRates {
                others: vec![],
                ..reading.clone()
            },
            ReadingRates::default()
        );
        let raw = include_str!("../../../data/captions.toml");
        let refused = |text: String, word: &str| {
            let error = parse_captions(&text).unwrap_err().to_string();
            assert!(error.contains(word), "{error}");
        };
        refused(raw.replace("devanagari = 15", "klingon = 23.5"), "klingon");
        refused(
            raw.replace("devanagari = 15", "devanagari = 0"),
            "devanagari",
        );
        refused(
            raw.replace("devanagari = 15", "devanagari = 500"),
            "devanagari",
        );
        refused(raw.replace("latin = 23.5\n", ""), "latin");
        refused(
            raw.replace("floor_seconds = 1.8", "floor_seconds = -1"),
            "floor_seconds",
        );
        refused(
            raw.replace("callout_seconds = 0.45", "callout_seconds = 30"),
            "callout_seconds",
        );
        // Another script may be given its own speed.
        let tamil = parse_captions(&raw.replace("devanagari = 15", "devanagari = 18\ntamil = 16"))
            .unwrap()
            .reading;
        assert_eq!(
            tamil.others,
            vec![(Script::Devanagari, 18.0), (Script::Tamil, 16.0)]
        );
    }

    #[test]
    fn moj_and_sharechat_have_vertical_presets_and_say_where_their_values_come_from() {
        let data = load().unwrap();
        for name in ["moj-vertical", "sharechat-vertical"] {
            let preset = data.preset(name).unwrap();
            assert_eq!((preset.width, preset.height), (1080, 1920), "{name}");
            assert_eq!(preset.aspect, topslate_core::Aspect::Vertical);
            let source = preset.source.as_deref().unwrap_or_default();
            assert!(source.contains("not published"), "{name}: {source}");
        }
        assert_eq!(data.preset("moj-vertical").unwrap().max_bytes, None);
        let sharechat = data.preset("sharechat-vertical").unwrap();
        assert_eq!(sharechat.max_bytes, Some(50_000_000));
        assert!(
            sharechat
                .source
                .as_deref()
                .unwrap()
                .contains("https://sharechat.com/faq/4/53")
        );
        // The existing presets say nothing they do not know.
        assert_eq!(data.preset("vertical-1080").unwrap().max_bytes, None);
        let raw = include_str!("../../../data/presets.toml");
        let error = parse_presets(&raw.replace("max_bytes = 50000000", "max_bytes = 0"))
            .unwrap_err()
            .to_string();
        assert!(error.contains("max_bytes"), "{error}");
    }

    #[test]
    fn audio_levels_load_and_bad_ones_are_refused() {
        let levels = load().unwrap().audio;
        assert_eq!(levels.duck_millibel, -1200);
        assert_eq!(levels.attack, Flicks::from_millis(150));
        let loud = include_str!("../../../data/audio.toml").replace("-600", "600");
        assert!(parse_audio(&loud).is_err());
    }

    #[test]
    fn the_provider_file_loads_and_rejects_a_negative_price_and_an_empty_model_name() {
        let gemini = load().unwrap().gemini;
        assert_eq!(gemini.host, "generativelanguage.googleapis.com");
        assert_eq!(gemini.image.price_2k, Micros(50_400));
        assert_eq!(gemini.music.model, "lyria-3.5");
        let raw = include_str!("../../../data/providers/gemini.toml");
        let negative = parse_provider(&raw.replace("\"0.0504\"", "\"-0.0504\""));
        assert!(negative.unwrap_err().to_string().contains("price_2k"));
        let nameless = parse_provider(&raw.replace("\"lyria-3.5\"", "\"  \""));
        assert!(nameless.unwrap_err().to_string().contains("model"));
        let missing = parse_provider(&raw.replace("[music]", "[musik]"));
        assert!(missing.unwrap_err().to_string().contains("[music]"));
    }

    #[test]
    fn the_text_alternatives_load_and_one_can_be_chosen() {
        let gemini = load().unwrap().gemini;
        assert_eq!(
            gemini.text_model_names(),
            [
                "gemini-3.8-flash",
                "gemini-4-hydrogen",
                "gemini-4-argon",
                "gemini-4-carbon",
                "gemini-3.1-pro-preview",
                "gemini-3.5-flash-lite",
                "gemini-3.1-flash-lite"
            ]
        );
        let argon = gemini.with_text_model("gemini-4-argon").unwrap();
        assert_eq!(argon.text.model, "gemini-4-argon");
        // The higher price is the one on file (the page shows a rise on 1 December).
        assert_eq!(argon.text.price_in_per_million, Micros(4_000_000));
        assert_eq!(argon.text.price_out_per_million, Micros(20_000_000));
        // Nothing else changes.
        assert_eq!(argon.image, gemini.image);
        assert_eq!(argon.speech, gemini.speech);
        assert_eq!(argon.transcribe, gemini.transcribe);
        assert_eq!(argon.music, gemini.music);
        let hydrogen = gemini.with_text_model("gemini-4-hydrogen").unwrap();
        assert_eq!(hydrogen.text.price_in_per_million, Micros(1_500_000));
        assert_eq!(hydrogen.text.price_out_per_million, Micros(7_500_000));
        let carbon = gemini.with_text_model("gemini-4-carbon").unwrap();
        assert_eq!(carbon.text.price_out_per_million, Micros(20_000_000));
        // The usual model can be named too; an unknown one cannot.
        assert_eq!(
            gemini.with_text_model("gemini-3.8-flash").unwrap().text,
            gemini.text
        );
        assert!(gemini.with_text_model("gemini-5-helium").is_none());
        assert!(gemini.with_text_model("").is_none());
    }

    fn without(listed_without: &[&str]) -> Vec<String> {
        let gemini = load().unwrap().gemini;
        gemini
            .text_model_names()
            .into_iter()
            .filter(|m| !listed_without.contains(&m.as_str()))
            .collect()
    }

    #[test]
    fn a_missing_text_model_is_stopped_upgraded_or_downgraded_by_policy() {
        let gemini = load().unwrap().gemini;
        let listed = without(&["gemini-3.1-pro-preview"]);

        // Listed: nothing to do, whatever the policy.
        for policy in [
            IfUnavailable::Stop,
            IfUnavailable::Upgrade,
            IfUnavailable::Downgrade,
        ] {
            assert_eq!(
                gemini.substitute_text_model("gemini-4-argon", &listed, policy),
                Ok(None)
            );
        }
        // Stop is the default and refuses, naming what is offered.
        assert_eq!(IfUnavailable::default(), IfUnavailable::Stop);
        let stopped = gemini
            .substitute_text_model("gemini-3.1-pro-preview", &listed, IfUnavailable::Stop)
            .unwrap_err();
        assert!(
            stopped.contains("gemini-3.1-pro-preview") && stopped.contains("gemini-4-argon"),
            "{stopped}"
        );

        // Upgrade: the cheapest model that costs the same or more. Pro costs 4.00 and 18.00 here, argon
        // 4.00 and 20.00. The price effect is reported.
        let up = gemini
            .substitute_text_model("gemini-3.1-pro-preview", &listed, IfUnavailable::Upgrade)
            .unwrap()
            .unwrap();
        assert_eq!(
            (up.asked.as_str(), up.used.as_str()),
            ("gemini-3.1-pro-preview", "gemini-4-argon")
        );
        assert_eq!(
            up.prices,
            Some((
                (Micros(4_000_000), Micros(18_000_000)),
                (Micros(4_000_000), Micros(20_000_000))
            ))
        );
        // Downgrade: the dearest model that costs the same or less: the usual 1.50 and 7.50.
        let down = gemini
            .substitute_text_model("gemini-3.1-pro-preview", &listed, IfUnavailable::Downgrade)
            .unwrap()
            .unwrap();
        assert_eq!(down.used, "gemini-3.8-flash");

        // Nothing better left: upgrade says so rather than choosing a worse one.
        let top = without(&["gemini-4-carbon", "gemini-4-argon"]);
        let error = gemini
            .substitute_text_model("gemini-4-carbon", &top, IfUnavailable::Upgrade)
            .unwrap_err();
        assert!(
            error.contains("nothing") || error.contains("no model"),
            "{error}"
        );
        // A model the data file has no price for cannot be placed among the others: any policy refuses.
        for policy in [
            IfUnavailable::Stop,
            IfUnavailable::Upgrade,
            IfUnavailable::Downgrade,
        ] {
            let error = gemini
                .substitute_text_model("gemini-5-helium", &listed, policy)
                .unwrap_err();
            assert!(error.contains("gemini-5-helium"), "{error}");
        }
    }

    #[test]
    fn a_picture_size_that_is_not_offered_is_stopped_upgraded_or_downgraded_by_policy() {
        let raw = include_str!("../../../data/providers/gemini.toml");
        let with_sizes = |sizes: &str| {
            parse_provider(&raw.replacen("sizes = [\"1k\", \"2k\", \"4k\"]", sizes, 1)).unwrap()
        };
        let all = with_sizes("sizes = [\"1k\", \"2k\", \"4k\"]");
        assert_eq!(all.image.sizes, ["1k", "2k", "4k"]);
        for policy in [
            IfUnavailable::Stop,
            IfUnavailable::Upgrade,
            IfUnavailable::Downgrade,
        ] {
            assert_eq!(all.substitute_image_size("4k", policy), Ok(None));
        }
        let small = with_sizes("sizes = [\"1k\", \"2k\"]");
        assert!(
            small
                .substitute_image_size("4k", IfUnavailable::Stop)
                .unwrap_err()
                .contains("1k, 2k")
        );
        assert!(
            small
                .substitute_image_size("4k", IfUnavailable::Upgrade)
                .is_err(),
            "nothing larger"
        );
        let down = small
            .substitute_image_size("4k", IfUnavailable::Downgrade)
            .unwrap()
            .unwrap();
        assert_eq!(
            (down.asked.as_str(), down.used.as_str(), down.prices),
            ("4k", "2k", None)
        );
        let gap = with_sizes("sizes = [\"1k\", \"4k\"]");
        assert_eq!(
            gap.substitute_image_size("2k", IfUnavailable::Upgrade)
                .unwrap()
                .unwrap()
                .used,
            "4k"
        );
        assert_eq!(
            gap.substitute_image_size("2k", IfUnavailable::Downgrade)
                .unwrap()
                .unwrap()
                .used,
            "1k"
        );
        // A size the program does not know is refused by every policy.
        assert!(
            gap.substitute_image_size("8k", IfUnavailable::Upgrade)
                .is_err()
        );
    }

    #[test]
    fn each_model_says_what_family_it_is_in_and_the_voice_says_what_it_was_tried_with() {
        let gemini = load().unwrap().gemini;
        assert_eq!(gemini.image.family, "image");
        assert_eq!(gemini.speech.family, "tts");
        assert_eq!(gemini.transcribe.family, "transcribe");
        assert_eq!(gemini.music.family, "lyria");
        assert_eq!(gemini.speech.tested_languages, ["en", "hi", "mr"]);
        let raw = include_str!("../../../data/providers/gemini.toml");
        let nameless = raw.replacen("family = \"tts\"", "family = \"\"", 1);
        assert!(
            parse_provider(&nameless)
                .unwrap_err()
                .to_string()
                .contains("family")
        );
    }

    #[test]
    fn each_text_model_says_how_much_it_writes_when_a_price_is_estimated() {
        let gemini = load().unwrap().gemini;
        assert_eq!(
            (
                gemini.text.research_output_tokens,
                gemini.text.script_output_tokens
            ),
            (2_000, 4_000)
        );
        // Measured 2026-11-13: one research with this model cost about 2.6 times the estimate.
        let hydrogen = gemini.with_text_model("gemini-4-hydrogen").unwrap().text;
        assert_eq!(hydrogen.research_output_tokens, 20_000);
        assert_eq!(hydrogen.script_output_tokens, 4_000);
        // A model with no figure of its own gets the usual ones.
        let argon = gemini.with_text_model("gemini-4-argon").unwrap().text;
        assert_eq!(
            (argon.research_output_tokens, argon.script_output_tokens),
            (2_000, 4_000)
        );
        let raw = include_str!("../../../data/providers/gemini.toml");
        for bad in ["0", "200001", "-5"] {
            let text = raw.replacen(
                "research_output_tokens = 2000",
                &format!("research_output_tokens = {bad}"),
                1,
            );
            let error = parse_provider(&text).unwrap_err().to_string();
            assert!(error.contains("research_output_tokens"), "{bad}: {error}");
        }
    }

    #[test]
    fn a_bad_or_repeated_text_alternative_is_refused() {
        let raw = include_str!("../../../data/providers/gemini.toml");
        let negative = raw.replacen(
            "price_in_per_million = \"4.00\"",
            "price_in_per_million = \"-4.00\"",
            1,
        );
        assert!(
            parse_provider(&negative)
                .unwrap_err()
                .to_string()
                .contains("price_in_per_million")
        );
        // The usual model listed again as an alternative, or two alternatives with one name.
        let again = raw.replacen(
            "model = \"gemini-4-argon\"",
            "model = \"gemini-3.8-flash\"",
            1,
        );
        assert!(
            parse_provider(&again)
                .unwrap_err()
                .to_string()
                .contains("gemini-3.8-flash")
        );
        let twice = raw.replacen(
            "model = \"gemini-3.1-flash-lite\"",
            "model = \"gemini-3.5-flash-lite\"",
            1,
        );
        assert!(
            parse_provider(&twice)
                .unwrap_err()
                .to_string()
                .contains("gemini-3.5-flash-lite")
        );
    }

    #[test]
    fn the_render_limits_load_and_bad_ones_are_refused() {
        assert_eq!(load().unwrap().render.max_draw_threads, 4);
        let raw = include_str!("../../../data/render.toml");
        for bad in ["0", "65", "-1"] {
            let text = raw.replace("max_draw_threads = 4", &format!("max_draw_threads = {bad}"));
            let error = parse_render(&text).unwrap_err().to_string();
            assert!(
                error.contains("max_draw_threads") || error.contains("render.toml"),
                "{bad}: {error}"
            );
        }
        assert!(parse_render("surprise = 1").is_err());
    }

    #[test]
    fn the_limiter_settings_load_and_bad_ones_are_refused() {
        let audio = load().unwrap().audio;
        assert_eq!(audio.limiter_window, Flicks::from_millis(5));
        assert_eq!(audio.limiter_most_millibel, 900);
        assert_eq!(audio.encode_margin_millibel, 100);
        let raw = include_str!("../../../data/audio.toml");
        let no_window = raw.replace("limiter_window_ms = 5", "limiter_window_ms = 0");
        let no_window = parse_audio(&no_window).unwrap_err().to_string();
        assert!(no_window.contains("limiter_window_ms"), "{no_window}");
        let too_deep = raw.replace(
            "limiter_most_millibel = 900",
            "limiter_most_millibel = 5000",
        );
        let too_deep = parse_audio(&too_deep).unwrap_err().to_string();
        assert!(too_deep.contains("limiter_most_millibel"), "{too_deep}");
    }

    #[test]
    fn the_provider_file_says_how_calls_are_spread_out() {
        let gemini = load().unwrap().gemini;
        assert_eq!(gemini.max_at_once, 8);
        // Not known yet for any model: 0 means calls are not spaced.
        assert_eq!(gemini.transcribe.requests_per_minute, 0);
        let raw = include_str!("../../../data/providers/gemini.toml");
        let paced = raw.replacen("requests_per_minute = 0", "requests_per_minute = 30", 1);
        assert_eq!(
            parse_provider(&paced).unwrap().image.requests_per_minute,
            30
        );
        let none = parse_provider(&raw.replace("max_at_once = 8", "max_at_once = 0"));
        assert!(none.unwrap_err().to_string().contains("max_at_once"));
        let negative = raw.replacen("requests_per_minute = 0", "requests_per_minute = -1", 1);
        let negative = parse_provider(&negative).unwrap_err().to_string();
        assert!(negative.contains("requests_per_minute"), "{negative}");
    }

    #[test]
    fn prompts_load_fill_and_refuse_unknown_placeholders() {
        let prompts = load().unwrap().prompts;
        assert_eq!(prompts.image.version, "image.v2");
        assert!(
            !prompts
                .image
                .fill(&[("camera", "push_in_35mm")])
                .contains("push_in_35mm")
        );
        let filled = prompts
            .music
            .fill(&[("title", "Batteries"), ("thesis", "use {braces} freely")]);
        assert!(filled.contains("\"Batteries\""), "{filled}");
        assert!(filled.contains("use {braces} freely"), "{filled}");
        assert!(!filled.contains("{title}"));
        let bad = parse_prompt("f", "v1", "Hello {name}", &["title"]);
        assert!(bad.unwrap_err().to_string().contains("{name}"));
        assert!(parse_prompt("f", "v1", "Hello {title", &["title"]).is_err());
        assert!(parse_prompt("f", "v1", "  ", &["title"]).is_err());
    }

    #[test]
    fn a_bad_presets_file_is_refused_with_the_reason() {
        let odd = "[[preset]]\nname = \"x\"\nwidth = 641\nheight = 360\naspect = \"16:9\"\nvideo_kbps = 1\naudio_kbps = 1\n";
        assert!(parse_presets(odd).unwrap_err().to_string().contains("even"));
        let twice = "[[preset]]\nname = \"x\"\nwidth = 2\nheight = 2\naspect = \"16:9\"\nvideo_kbps = 1\naudio_kbps = 1\n".repeat(2);
        assert!(
            parse_presets(&twice)
                .unwrap_err()
                .to_string()
                .contains("twice")
        );
        let sideways = "[[preset]]\nname = \"x\"\nwidth = 360\nheight = 640\naspect = \"16:9\"\nvideo_kbps = 1\naudio_kbps = 1\n";
        assert!(
            parse_presets(sideways)
                .unwrap_err()
                .to_string()
                .contains("shape")
        );
        assert!(parse_presets("nonsense = [").is_err());
        assert!(
            parse_presets("")
                .unwrap_err()
                .to_string()
                .contains("no presets")
        );
    }
}
