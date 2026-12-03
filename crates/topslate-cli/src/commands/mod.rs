//! The commands, and what they share.

mod chat;
mod doctor;
mod edit;
mod footage;
mod generate;
mod highlights;
mod key;
mod list;
mod make;
mod mcp;
mod models;
mod registry;
mod render;
mod research;
mod run;
mod sidecars;
mod simple;
mod spec;
mod timeline;
mod words;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use topslate_data::Data;
use topslate_export::{Cancel, ExportReport};
use topslate_jobs::{Caps, DayLedger, FileLedger, MemoryLedger, TokioPause};
use topslate_media::Ffmpeg;
use topslate_pipeline::{Engine, EstimateReport, Options, PipelineError, RunnerParts, VoiceCheck};
use topslate_policy::{
    Action, Actor, Context, Decision, Effects, Level, Publishing, Room, Spend, decide,
};
use topslate_providers::gemini::Gemini;
use topslate_providers::openai::OpenAiCompatible;
use topslate_providers::{Providers, fake};
use topslate_secrets::Redactor;
use topslate_store::StoreError;

use crate::args::{Cli, Command, Make, Presets, Provider, StandIn, VoiceCheckArg};
use crate::output::{Failure, dollars_up};

pub async fn dispatch(cli: &Cli) -> Result<(), Failure> {
    let json = cli.json;
    match &cli.command {
        Command::New {
            project_dir,
            spec,
            title,
            topic,
            thesis,
            shape,
        } => simple::new(
            json,
            project_dir,
            spec.as_deref(),
            title.as_deref(),
            topic.as_deref(),
            thesis.as_deref(),
            shape.as_deref(),
        ),
        Command::Research {
            project_dir,
            scenes,
            seconds,
            provider,
            spend,
        } => research::run(json, project_dir, *scenes, *seconds, provider, spend).await,
        Command::Draft { project_dir } => simple::draft(json, project_dir),
        Command::Status { project_dir } => simple::status(json, project_dir),
        Command::Make {
            project_dir,
            what,
            prompt,
            shape,
            voice,
            language,
            image_size,
            first_frame,
            last_frame,
            picture,
            video,
            sound,
            seconds,
            price_only,
            provider,
            spend,
        } => {
            let asked = make::Asked {
                what: *what,
                prompt: prompt.as_deref(),
                shape: shape.as_deref(),
                voice: voice.as_deref(),
                language: language.as_deref(),
                image_size: *image_size,
                first_frame: first_frame.as_deref(),
                last_frame: last_frame.as_deref(),
                picture: picture.as_deref(),
                video: video.as_deref(),
                sound: sound.as_deref(),
                seconds: *seconds,
                price_only: *price_only,
            };
            make::run(json, project_dir, &asked, provider, spend).await
        }
        Command::Resume {
            project_dir,
            provider,
        } => make::resume(json, project_dir, provider).await,
        Command::Import { project_dir, files } => footage::import(json, project_dir, files),
        Command::Assets { project_dir } => footage::assets(json, project_dir),
        Command::ExportTimeline {
            project_dir,
            otio,
            edl,
            piece_preset,
        } => {
            timeline::run(
                json,
                project_dir,
                otio.as_deref(),
                edl.as_deref(),
                piece_preset.as_deref(),
            )
            .await
        }
        Command::Edit {
            project_dir,
            action,
        } => edit::edit(json, project_dir, action),
        Command::Transcribe {
            project_dir,
            recogniser,
            language,
            allow_unlisted_model,
            provider,
            spend,
        } => {
            words::transcribe(
                json,
                project_dir,
                provider,
                recogniser.as_deref(),
                language.as_deref(),
                *allow_unlisted_model,
                spend,
            )
            .await
        }
        Command::Transcript { project_dir } => words::transcript(json, project_dir),
        Command::Cut {
            project_dir,
            words,
            pauses_over,
            fillers,
        } => words::cut(json, project_dir, words, *pauses_over, *fillers),
        Command::Highlights {
            project_dir,
            count,
            seconds,
            provider,
            spend,
        } => highlights::highlights(json, project_dir, *count, seconds, provider, spend).await,
        Command::Clips { project_dir } => highlights::clips(json, project_dir),
        Command::Undo { project_dir } => edit::undo(json, project_dir),
        Command::Redo { project_dir } => edit::redo(json, project_dir),
        Command::Estimate {
            project_dir,
            provider,
            make,
        } => simple::estimate(json, project_dir, provider, make).await,
        Command::Generate {
            project_dir,
            provider,
            make,
            spend,
        } => generate::run(json, project_dir, provider, make, spend).await,
        Command::Render {
            project_dir,
            presets,
            copy,
        } => render::run(json, project_dir, presets, *copy).await,
        Command::Run {
            target,
            provider,
            make,
            spend,
            presets,
        } => run::run(json, target, provider, make, spend, presets).await,
        Command::Doctor => doctor::run(json).await,
        Command::Commands => list::run(json),
        Command::Mcp {
            roots,
            max_approve,
            level,
        } => mcp::run(roots, *max_approve, *level).await,
        Command::Key { action } => key::run(json, action).await,
        Command::Spec { action } => spec::run(json, action),
        Command::Models { action } => registry::run(json, action),
        Command::Sidecar {
            action: crate::args::SidecarAction::StandIn { kind },
        } => {
            topslate_sidecar::standin::run(match kind {
                crate::args::StandInKind::Speech => topslate_sidecar::Kind::Speech,
                crate::args::StandInKind::Transcribe => topslate_sidecar::Kind::Transcribe,
            });
            Ok(())
        }
        Command::Sidecar {
            action: crate::args::SidecarAction::Parler { speaker, known },
        } => {
            sidecars::parler(speaker, known, &data()?);
            Ok(())
        }
        Command::Sidecar {
            action: crate::args::SidecarAction::Whisper { model },
        } => {
            sidecars::whisper(model).run();
            Ok(())
        }
        Command::Chat {
            project_dir,
            with,
            profile,
            model,
            level,
            max_approve,
            resume,
        } => {
            chat::run(
                json,
                project_dir,
                *with,
                profile.as_deref(),
                model.as_deref(),
                *level,
                *max_approve,
                resume.as_deref(),
            )
            .await
        }
    }
}

impl From<PipelineError> for Failure {
    fn from(error: PipelineError) -> Failure {
        match error {
            PipelineError::NeedsApproval {
                estimate,
                committed,
                cap,
                which,
            } => Failure::NeedsApproval {
                estimate,
                message: format!(
                    "This would spend {estimate} with {committed} already spent, and the {which} limit is {cap}.\n\
                     Raise the limit with --{which}-cap {} if that is what you want.",
                    dollars_up(cap + estimate)
                ),
            },
            PipelineError::Blocked(problems) => Failure::Blocked(problems),
            PipelineError::SpecInvalid(reason) => Failure::Usage(format!(
                "The spec file in the project cannot be used, so nothing was changed: {reason}"
            )),
            PipelineError::Cancelled => Failure::Interrupted,
            PipelineError::Store(StoreError::NotAProject(path)) => {
                Failure::Usage(format!("`{}` is not a project folder.", path.display()))
            }
            other => Failure::Failed(other.to_string()),
        }
    }
}

pub(crate) fn ffmpeg() -> Result<Ffmpeg, Failure> {
    Ffmpeg::locate().map_err(|e| {
        Failure::Failed(format!(
            "{e}\nThe media helper is built with: bash tools/ffmpeg/build.sh (or set TOPSLATE_FFMPEG_DIR)."
        ))
    })
}

pub(crate) fn data() -> Result<Data, Failure> {
    topslate_data::load()
        .map_err(|e| Failure::Failed(format!("a built-in data file is wrong: {e}")))
}

/// The choices for this run: what the command line gives, else what the project
/// was last made with, else the defaults. The result is remembered by the project,
/// so a later run without flags does the same work.
pub(crate) fn options(
    make: &Make,
    engine: &Engine,
    provider: &Provider,
) -> Result<Options, Failure> {
    let remembered = engine.remembered_options()?;
    let mut options = remembered.clone().unwrap_or_default();
    let defaults = Options::default();
    // Says so when a remembered choice differs from the default and no flag replaced it.
    let mut kept = Vec::new();

    match &make.voice {
        Some(voice) => options.voice = voice.clone(),
        None if options.voice != defaults.voice => kept.push(format!("voice: {}", options.voice)),
        None => {}
    }
    match &make.language {
        Some(language) => options.language = Some(language.clone()),
        None => {
            if let Some(language) = &options.language {
                kept.push(format!("language: {language}"));
            }
        }
    }
    match make.image_size {
        Some(size) => options.image_size = size.into(),
        None if options.image_size != defaults.image_size => {
            kept.push(format!("picture size: {}", size_name(options.image_size)))
        }
        None => {}
    }
    if make.no_music {
        options.music = false;
    } else if make.music {
        options.music = true;
    } else if !options.music {
        kept.push("music: none".to_string());
    }
    if make.no_transcribe {
        options.transcribe = false;
    } else if make.transcribe {
        options.transcribe = true;
    } else if !options.transcribe {
        kept.push("word timings: estimated".to_string());
    }

    for (flag, slot, label) in [
        (
            &make.voice_provider,
            &mut options.voice_provider,
            "voice provider",
        ),
        (&make.recogniser, &mut options.recogniser, "recogniser"),
    ] {
        match flag.as_deref() {
            Some("default") => *slot = None,
            Some(name) => *slot = Some(name.to_string()),
            None => {
                if let Some(name) = slot {
                    kept.push(format!("{label}: {name}"));
                }
            }
        }
    }

    match make.voice_check {
        Some(VoiceCheckArg::Warn) => options.voice_check = VoiceCheck::Warn,
        Some(VoiceCheckArg::Block) => options.voice_check = VoiceCheck::Block,
        None if options.voice_check == VoiceCheck::Block => {
            kept.push("voice check: block".to_string());
        }
        None => {}
    }

    // The note is about the provider's voice model: it does not apply to a sidecar or to recordings.
    if let (Some(language), None, None) = (&options.language, &options.voice_provider, &make.voices)
    {
        let tried = data()?.gemini.speech.tested_languages;
        let code = language
            .split('-')
            .next()
            .unwrap_or(language)
            .to_lowercase();
        if !tried.contains(&code) {
            eprintln!(
                "Note: `{language}` has not been tried with this voice model (tried: {}), so the speech may not be good. Listen to the first scene before making them all.",
                tried.join(", ")
            );
        }
    }
    if !kept.is_empty() {
        eprintln!("Using the project's earlier choices ({}).", kept.join("; "));
    }
    if remembered.as_ref() != Some(&options) {
        engine.remember_options(&options)?;
    }
    // A size the picture model does not offer is replaced for this run only: the project keeps
    // the size that was asked for, so a later run on a model that offers it makes what was meant.
    let asked = size_name(options.image_size);
    let policy = models::policy(provider);
    if let Some(substitution) = data()?
        .gemini
        .substitute_image_size(asked, policy)
        .map_err(Failure::Failed)?
    {
        eprintln!("{}", models::describe(&substitution));
        if let Some(size) = size_from(&substitution.used) {
            options.image_size = size;
        }
    }
    Ok(options)
}

fn size_name(size: topslate_providers::ImageSize) -> &'static str {
    match size {
        topslate_providers::ImageSize::K1 => "1k",
        topslate_providers::ImageSize::K2 => "2k",
        topslate_providers::ImageSize::K4 => "4k",
    }
}

fn size_from(name: &str) -> Option<topslate_providers::ImageSize> {
    match name {
        "1k" => Some(topslate_providers::ImageSize::K1),
        "2k" => Some(topslate_providers::ImageSize::K2),
        "4k" => Some(topslate_providers::ImageSize::K4),
        _ => None,
    }
}

/// Providers, the day's spending record and the redactor that go together.
/// Stand-ins never touch the real day's spending record.
fn providers(
    provider: &Provider,
    ffmpeg: &Ffmpeg,
    data: &Data,
) -> Result<(Providers, Arc<dyn DayLedger>, Redactor), Failure> {
    let memory = || -> Arc<dyn DayLedger> { Arc::new(MemoryLedger::default()) };
    // Offline and no stand-ins: nothing from the cloud; the local pieces are put in place later.
    if provider.offline && provider.stand_in.is_none() {
        return Ok((
            topslate_providers::offline::providers(),
            memory(),
            Redactor::default(),
        ));
    }
    match provider.stand_in {
        Some(StandIn::Free) => Ok((fake::providers(ffmpeg), memory(), Redactor::default())),
        Some(StandIn::Priced) => Ok((
            fake::priced(ffmpeg, &data.gemini),
            memory(),
            Redactor::default(),
        )),
        None => {
            let key = key::load()?.ok_or_else(|| Failure::Failed(key::NO_KEY.to_string()))?;
            let mut redactor = Redactor::default();
            redactor.register(&key);
            let gemini = Gemini::new(data.gemini.clone(), key, None)
                .map_err(|e| Failure::Failed(e.to_string()))?;
            let ledger: Arc<dyn DayLedger> = Arc::new(FileLedger::at(FileLedger::default_path()));
            Ok((gemini.providers(), ledger, redactor))
        }
    }
}

/// Opens a project with the chosen providers.
/// The data files, with the text model the person chose, if they chose one.
pub(crate) fn data_for(provider: &Provider) -> Result<Data, Failure> {
    let mut data = data()?;
    // With another text service, `--text-model` names one of that service's models instead.
    if let (Some(name), None) = (&provider.text_model, &provider.text_provider) {
        data.gemini = data.gemini.with_text_model(name).ok_or_else(|| {
            Failure::Usage(format!(
                "`{name}` is not a text model this program has a price for. Choose one of: {}.",
                data.gemini.text_model_names().join(", ")
            ))
        })?;
    }
    Ok(data)
}

pub(crate) fn engine(dir: &Path, provider: &Provider, caps: Caps) -> Result<Arc<Engine>, Failure> {
    engine_with(dir, provider, caps, None)
}

/// As `engine`, with the pictures taken from `pictures` (a folder) when one is given. The scenes
/// are read from the project, so the project has to exist; a folder that does not fit them stops
/// the command here, before anything is spent.
pub(crate) fn engine_with(
    dir: &Path,
    provider: &Provider,
    caps: Caps,
    make: Option<&Make>,
) -> Result<Arc<Engine>, Failure> {
    engine_and_sidecars(dir, provider, caps, make).map(|(engine, _)| engine)
}

/// The sidecars chosen for a run, so that they can be started before anything is made.
#[derive(Default)]
pub(crate) struct ChosenSidecars {
    speech: Option<Arc<topslate_providers::sidecar::SidecarSpeech>>,
    transcriber: Option<Arc<topslate_providers::sidecar::SidecarTranscriber>>,
}

impl ChosenSidecars {
    /// Starts each chosen sidecar that the estimate says has work to do, and keeps it. One that
    /// cannot be used (the wrong kind, a price, a model that is not registered) stops the command
    /// here, before anything is made or spent. A sidecar with nothing to do is not started.
    pub(crate) fn start_for(&self, estimate: &EstimateReport) -> Result<(), Failure> {
        use topslate_jobs::JobKind;
        let has_work = |kind: JobKind| estimate.lines.iter().any(|l| l.kind == kind && l.count > 0);
        let unusable = |e: topslate_providers::ProviderError| {
            Failure::Failed(format!("{e} Nothing was made and nothing was spent."))
        };
        if let Some(speech) = &self.speech
            && has_work(JobKind::Speech)
        {
            speech.ready().map_err(unusable)?;
        }
        if let Some(transcriber) = &self.transcriber
            && has_work(JobKind::Transcribe)
        {
            transcriber.ready().map_err(unusable)?;
        }
        Ok(())
    }
}

/// As `engine_with`, also handing back the sidecars that were chosen.
pub(crate) fn engine_and_sidecars(
    dir: &Path,
    provider: &Provider,
    caps: Caps,
    make: Option<&Make>,
) -> Result<(Arc<Engine>, ChosenSidecars), Failure> {
    let pictures = make.and_then(|m| m.pictures.as_deref());
    let data = data_for(provider)?;
    let ffmpeg = ffmpeg()?;
    let (mut providers, ledger, mut redactor) = providers(provider, &ffmpeg, &data)?;
    if let Some(name) = &provider.text_provider {
        if provider.offline {
            text_service_is_local(name, &data)?;
        }
        let text = text_service(name, provider.text_model.as_deref(), &data, &mut redactor)?;
        providers = text.apply(providers);
    }
    let voices = make.and_then(|m| m.voices.as_deref());
    if pictures.is_some() || voices.is_some() {
        let scenes: Vec<topslate_providers::own::SceneKey> = {
            let store = topslate_store::ProjectStore::open(dir).map_err(|e| match e {
                StoreError::NotAProject(path) => {
                    Failure::Usage(format!("`{}` is not a project folder.", path.display()))
                }
                other => Failure::Failed(other.to_string()),
            })?;
            // A hand edit to the script is taken before any work, so the folders are checked
            // against the script the run will follow.
            store
                .spec_to_follow()
                .map_err(|e| Failure::Failed(e.to_string()))?
                .front
                .scenes
                .iter()
                .map(|s| topslate_providers::own::SceneKey {
                    id: s.id.clone(),
                    title: s.title.clone(),
                    narration: s.narration.clone(),
                    style: s.opuscar_style.clone(),
                    footage: s.footage.is_some(),
                })
                .collect()
        };
        if let Some(folder) = pictures {
            providers = topslate_providers::own::own_pictures(providers, folder, &scenes)
                .map_err(|e| Failure::Failed(format!("{e}. Nothing was spent.")))?;
        }
        if let Some(folder) = voices {
            providers = topslate_providers::own::own_voices(providers, folder, &scenes)
                .map_err(|e| Failure::Failed(format!("{e}. Nothing was spent.")))?;
        }
    }
    let mut chosen = ChosenSidecars::default();
    if let Some(make) = make {
        (providers, chosen) = with_sidecars(providers, dir, make, &data)?;
    }
    Ok((
        open(dir, providers, ledger, redactor, ffmpeg, data, caps)?,
        chosen,
    ))
}

/// Puts the chosen sidecars in place of the provider's voice and transcriber. The choice is what
/// the command line gives, else what the project remembers; `default` means the provider's own.
/// A name that is not known, or a sidecar whose program is not installed, stops the command here,
/// before anything is made.
fn with_sidecars(
    mut providers: Providers,
    dir: &Path,
    make: &Make,
    data: &Data,
) -> Result<(Providers, ChosenSidecars), Failure> {
    use topslate_data::SidecarKind;
    let allow = make.allow_unlisted_model;
    let mut handles = ChosenSidecars::default();
    use topslate_providers::sidecar::{SidecarSpeech, SidecarTranscriber};
    let remembered = match (&make.voice_provider, &make.recogniser) {
        // Both given: the project need not be read.
        (Some(_), Some(_)) => None,
        _ => topslate_store::ProjectStore::open(dir)
            .ok()
            .and_then(|store| {
                topslate_pipeline::remembered_options_in(&store)
                    .ok()
                    .flatten()
            }),
    };
    let chosen = |flag: &Option<String>, kept: Option<String>| match flag.as_deref() {
        Some("default") => None,
        Some(name) => Some(name.to_string()),
        None => kept,
    };
    let voice = chosen(
        &make.voice_provider,
        remembered.as_ref().and_then(|o| o.voice_provider.clone()),
    );
    let ears = chosen(
        &make.recogniser,
        remembered.as_ref().and_then(|o| o.recogniser.clone()),
    );
    // Recordings of your own take the place of any voice, a remembered voice sidecar included.
    if let Some(name) = voice.filter(|_| make.voices.is_none()) {
        let config = sidecars::config(&name, SidecarKind::Speech, data, allow)?;
        providers.models.speech = format!("sidecar-{name}");
        let speech = Arc::new(SidecarSpeech::new(config));
        handles.speech = Some(speech.clone());
        providers.speech = speech;
    }
    if let Some(name) = ears {
        let config = sidecars::config(&name, SidecarKind::Transcribe, data, allow)?;
        providers.models.transcribe = format!("sidecar-{name}");
        let transcriber = Arc::new(SidecarTranscriber::new(config));
        handles.transcriber = Some(transcriber.clone());
        providers.transcriber = transcriber;
    }
    Ok((providers, handles))
}

/// With `--offline`, a text service must be on this computer: its address (or the one
/// `TOPSLATE_TEXT_PROVIDER_URL` gives) must be `localhost`, `127.0.0.1` or `[::1]`.
fn text_service_is_local(name: &str, data: &Data) -> Result<(), Failure> {
    let profile = data.compatible.profile(name).ok_or_else(|| {
        Failure::Usage(format!(
            "`{name}` is not a text provider this program knows."
        ))
    })?;
    let address = match std::env::var("TOPSLATE_TEXT_PROVIDER_URL") {
        Ok(text) if !text.trim().is_empty() => text.trim().to_string(),
        _ => profile.base_url.clone(),
    };
    let host = address
        .parse::<url::Url>()
        .ok()
        .and_then(|u| u.host_str().map(str::to_string));
    match host.as_deref() {
        Some("localhost" | "127.0.0.1" | "[::1]" | "::1") => Ok(()),
        _ => Err(Failure::Usage(format!(
            "With --offline the text provider must be a server on this computer, and `{address}` is not on this computer."
        ))),
    }
}

/// With `--offline`, the work an estimate lists that would still go to the cloud, each with the
/// way to do it on this computer. Empty when all of it is local.
pub(crate) fn offline_gaps(engine: &Engine, estimate: &EstimateReport) -> Vec<String> {
    use topslate_jobs::JobKind;
    let models = engine.models();
    let unavailable = |model: &str| model == topslate_providers::offline::UNAVAILABLE;
    let mut gaps = Vec::new();
    for line in estimate.lines.iter().filter(|l| l.count > 0) {
        let (model, need) = match line.kind {
            JobKind::Image => (
                &models.image,
                "pictures: use --pictures FOLDER (or --stand-in)",
            ),
            JobKind::Speech => (
                &models.speech,
                "voices: use --voices FOLDER or --voice-provider NAME (a sidecar)",
            ),
            JobKind::Transcribe => (
                &models.transcribe,
                "word timings: use --recogniser NAME (a sidecar) or --no-transcribe",
            ),
            JobKind::Music => (
                &models.music,
                "music: there is no local music; use --no-music",
            ),
            JobKind::Research | JobKind::Storyboard | JobKind::Highlights => (
                &models.research,
                "research and the script: use --text-provider local",
            ),
            JobKind::Export => continue,
            // No provider on this computer makes these yet; only the placeholders do.
            JobKind::Video | JobKind::ImageEdit | JobKind::Lipsync | JobKind::Upscale => {
                let need = "video, picture edits, lip sync and upscaling: only --stand-in makes them on this computer";
                if !gaps.contains(&need.to_string()) {
                    gaps.push(need.to_string());
                }
                continue;
            }
        };
        if unavailable(model) && !gaps.contains(&need.to_string()) {
            gaps.push(need.to_string());
        }
    }
    gaps
}

/// Stops an offline command whose work would still go to the cloud.
pub(crate) fn refuse_offline_gaps(
    provider: &Provider,
    engine: &Engine,
    estimate: &EstimateReport,
) -> Result<(), Failure> {
    if !provider.offline {
        return Ok(());
    }
    let gaps = offline_gaps(engine, estimate);
    if gaps.is_empty() {
        return Ok(());
    }
    Err(Failure::Usage(format!(
        "With --offline nothing may come from the cloud, and these steps would:\n  - {}\nNothing was made and nothing was spent.",
        gaps.join("\n  - ")
    )))
}

/// The text service the person chose, ready to use; its key, when its profile has one, is added to
/// what `redactor` hides. The address
/// is the profile's unless `TOPSLATE_TEXT_PROVIDER_URL` gives another (a local server on another
/// port); either way it must be https, or a server on this computer.
pub(super) fn text_service(
    name: &str,
    model: Option<&str>,
    data: &Data,
    redactor: &mut Redactor,
) -> Result<OpenAiCompatible, Failure> {
    let profile = data.compatible.profile(name).ok_or_else(|| {
        Failure::Usage(format!(
            "`{name}` is not a text provider this program knows. The ones in data/providers/openai-compatible.toml are: {}.",
            data.compatible.names().join(", ")
        ))
    })?;
    let key = match &profile.key_name {
        None => None,
        Some(key_name) => Some(key::load_named(key_name)?.ok_or_else(|| {
            Failure::Failed(format!(
                "The text provider `{name}` needs a key, kept in the Keychain under the name `{key_name}`, and none is stored. (`topslate key set` only knows Gemini so far; storing a key for this kind of service is not built yet.)"
            ))
        })?),
    };
    let url = match std::env::var("TOPSLATE_TEXT_PROVIDER_URL") {
        Ok(text) if !text.trim().is_empty() => Some(text.trim().parse().map_err(|e| {
            Failure::Usage(format!("TOPSLATE_TEXT_PROVIDER_URL is not an address: {e}"))
        })?),
        _ => None,
    };
    if let Some(key) = &key {
        redactor.register(key);
    }
    OpenAiCompatible::new(profile.clone(), model, key, url)
        .map_err(|e| Failure::Usage(e.to_string()))
}

fn open(
    dir: &Path,
    providers: Providers,
    ledger: Arc<dyn DayLedger>,
    redactor: Redactor,
    ffmpeg: Ffmpeg,
    data: Data,
    caps: Caps,
) -> Result<Arc<Engine>, Failure> {
    let parts = RunnerParts {
        caps,
        ledger,
        pause: Arc::new(TokioPause),
        redactor,
    };
    Ok(Arc::new(Engine::open(dir, providers, ffmpeg, data, parts)?))
}

/// An engine that only renders and reports: no provider is ever called.
pub(crate) fn offline_engine(dir: &Path) -> Result<Arc<Engine>, Failure> {
    let data = data()?;
    let ffmpeg = ffmpeg()?;
    open(
        dir,
        fake::providers(&ffmpeg),
        Arc::new(MemoryLedger::default()),
        Redactor::default(),
        ffmpeg,
        data,
        Caps::default(),
    )
}

/// Prints job events and render progress on standard error.
pub(crate) fn watch(engine: &Arc<Engine>) {
    use topslate_jobs::JobEvent;
    let mut events = engine.events();
    tokio::spawn(async move {
        while let Ok(event) = events.recv().await {
            match event {
                JobEvent::Succeeded { cost, .. } => eprintln!("job done ({cost})"),
                JobEvent::Retrying {
                    attempt, wait_ms, ..
                } => {
                    eprintln!(
                        "job failed on attempt {attempt}; trying again in {} s",
                        wait_ms / 1_000
                    )
                }
                JobEvent::Failed { reason, .. } => eprintln!("job failed: {reason}"),
                _ => {}
            }
        }
    });
}

/// Stops the run when the person presses Control-C.
pub(crate) fn interrupt_on_ctrl_c(engine: &Arc<Engine>) -> Cancel {
    let cancel = Cancel::new();
    let (engine, flag) = (engine.clone(), cancel.clone());
    tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            flag.cancel();
            engine.cancel();
        }
    });
    cancel
}

/// Records the caption choice given, if one was, and says when Roman letters are used.
pub(crate) fn choose_captions(engine: &Arc<Engine>, presets: &Presets) -> Result<(), Failure> {
    if let Some(choice) = presets.captions {
        engine.set_hinglish_captions(choice == crate::args::CaptionsArg::Hinglish)?;
    }
    if engine.hinglish_captions()? {
        eprintln!("Captions in Roman letters (Hinglish). `--captions script` goes back.");
    }
    Ok(())
}

pub(crate) fn preset_names(presets: &Presets) -> Result<Vec<String>, Failure> {
    let known = data()?;
    let names: Vec<String> = if presets.names.is_empty() {
        vec!["landscape-1080".to_string(), "vertical-1080".to_string()]
    } else {
        presets.names.clone()
    };
    for name in &names {
        if known.preset(name).is_none() {
            let all: Vec<&str> = known.presets.iter().map(|p| p.name.as_str()).collect();
            return Err(Failure::Usage(format!(
                "There is no export preset called `{name}`. Choose from: {}.",
                all.join(", ")
            )));
        }
    }
    Ok(names)
}

/// Stops, with the command to run, when a paid step has not been approved.
/// Holds the project's work lock while a command makes things for it, or says that another program
/// is working on it.
pub(crate) fn hold(dir: &Path) -> Result<topslate_store::WorkLock, Failure> {
    topslate_store::WorkLock::take(dir).map_err(|e| Failure::Failed(e.to_string()))
}

pub(crate) fn require_approval(
    estimate: &EstimateReport,
    approve: Option<topslate_core::Micros>,
    how_to_continue: &str,
) -> Result<(), Failure> {
    // The same function that decides for an agent decides for a person: a spend asks unless nothing
    // is spent or an approval covers it. The caps are the jobs' own, so the room here is unlimited,
    // and a person's approval has no ceiling.
    let everything = topslate_core::Micros(i64::MAX);
    let context = Context {
        level: Level::Make,
        room: Room {
            project: everything,
            day: everything,
        },
        approval: approve,
        max_approve: everything,
        auto_spend: topslate_core::Micros::ZERO,
        publishing: Publishing {
            standing: Vec::new(),
            max_per_day: 0,
            published_today: 0,
        },
    };
    let action = Action {
        name: how_to_continue.to_string(),
        actor: Actor::Person,
        effects: Some(Effects::spends(Spend::Known(estimate.total))),
    };
    match decide(&context, &action) {
        Decision::Allow => return Ok(()),
        Decision::Refuse { reason, .. } => return Err(Failure::Failed(reason)),
        Decision::Ask { .. } => {}
    }
    let mut message = format!("This would spend about {}:\n", estimate.total);
    for line in &estimate.lines {
        message.push_str(&format!(
            "  {} × {} = {}\n",
            line.count,
            line.kind.as_str(),
            line.cost
        ));
    }
    if let Some(allowed) = approve {
        message.push_str(&format!("That is more than the {allowed} you approved.\n"));
    }
    message.push_str(&format!(
        "To go ahead, run it again with: {how_to_continue} --approve {}",
        dollars_up(estimate.total)
    ));
    Err(Failure::NeedsApproval {
        estimate: estimate.total,
        message,
    })
}

/// A report as JSON, with the verdict and speed written out.
pub(crate) fn report_json(report: &ExportReport) -> serde_json::Value {
    let mut value = serde_json::to_value(report).unwrap_or_default();
    value["passed"] = serde_json::json!(report.passed());
    value["speed"] = serde_json::json!((report.speed() * 10.0).round() / 10.0);
    value
}

pub(crate) fn describe_report(report: &ExportReport) -> String {
    let mut text = format!(
        "{}\n  {} · {} frames · {:.1}× real time\n",
        report.video.display(),
        crate::output::seconds(report.duration),
        report.frames,
        report.speed()
    );
    if let Some(copy) = &report.copy {
        if copy.copied {
            text.push_str(&format!(
                "  picture copied from the footage: {} frames as they were, {} drawn again\n",
                copy.copied_frames, copy.reencoded_frames
            ));
        } else {
            text.push_str("  picture drawn again, not copied:\n");
            for reason in &copy.reasons {
                text.push_str(&format!("    - {reason}\n"));
            }
        }
    }
    for check in &report.checks {
        text.push_str(&format!(
            "  {} {}: {}\n",
            if check.passed { "ok " } else { "FAIL" },
            check.name,
            check.detail
        ));
    }
    text
}

pub(crate) fn project_path_for(spec: &Path) -> PathBuf {
    let name = spec
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let stem = [".video.spec.md", ".spec.md", ".md"]
        .iter()
        .find_map(|suffix| name.strip_suffix(suffix))
        .unwrap_or(&name);
    spec.with_file_name(format!("{stem}.{}", topslate_brand::PROJECT_EXTENSION))
}

#[cfg(test)]
mod tests {
    use topslate_core::Micros;
    use topslate_jobs::JobKind;
    use topslate_pipeline::{EstimateLine, EstimateReport};

    use super::require_approval;
    use crate::output::Failure;

    fn estimate(total: i64) -> EstimateReport {
        EstimateReport {
            lines: if total == 0 {
                vec![]
            } else {
                vec![EstimateLine {
                    kind: JobKind::Image,
                    count: 12,
                    cost: Micros(total),
                }]
            },
            total: Micros(total),
            seconds: 0,
        }
    }

    fn needs(result: Result<(), Failure>) -> (Micros, String) {
        match result {
            Err(Failure::NeedsApproval { estimate, message }) => (estimate, message),
            other => panic!("expected a question, got {other:?}"),
        }
    }

    #[test]
    fn nothing_to_pay_and_a_big_enough_approval_go_ahead() {
        assert!(require_approval(&estimate(0), None, "x").is_ok());
        assert!(require_approval(&estimate(780_800), Some(Micros(780_800)), "x").is_ok());
        assert!(require_approval(&estimate(780_800), Some(Micros(2_000_000)), "x").is_ok());
    }

    #[test]
    fn without_enough_approval_the_price_and_the_way_to_go_on_are_told() {
        let (price, message) = needs(require_approval(
            &estimate(780_800),
            None,
            "topslate run a.md",
        ));
        assert_eq!(price, Micros(780_800));
        assert!(
            message.starts_with("This would spend about $0.7808:\n"),
            "{message}"
        );
        assert!(message.contains("  12 × image = $0.7808\n"), "{message}");
        assert!(
            message.ends_with("To go ahead, run it again with: topslate run a.md --approve 0.79"),
            "{message}"
        );
        assert!(!message.contains("you approved"), "{message}");

        let (_, message) = needs(require_approval(
            &estimate(780_800),
            Some(Micros(500_000)),
            "topslate run a.md",
        ));
        assert!(
            message.contains("That is more than the $0.50 you approved.\n"),
            "{message}"
        );
    }
}
