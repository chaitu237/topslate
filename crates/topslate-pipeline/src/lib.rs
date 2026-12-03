//! Production steps as one engine.
//!
//! `estimate` says what the remaining paid work would cost, `generate` does
//! it (pictures, voices, word timings, music, and the scene lengths that
//! follow from the voices), and `render` writes the finished videos. Every
//! paid call is a job, so running the same thing twice pays nothing the
//! second time, and a run that stops at a spend cap has spent nothing yet.

mod draft;
mod estimate;
mod footage;
mod generate;
mod highlights;
mod make;
mod plan;
mod reframe;
mod render;
mod research;
mod words;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

pub use draft::{DraftReport, draft_parts};
pub use footage::{Imported, Listed, free_disk_bytes, import_footage, list_footage, needs_proxy};
pub use highlights::HighlightReport;
pub use make::{DIRECT_PROMPT_VERSION, MadeReport, OneOff};
pub use research::ResearchReport;
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;
use topslate_core::{AssetHash, Command, EditError, Flicks, Micros, Problem, SceneId};
use topslate_data::Data;
use topslate_export::ExportError;
use topslate_jobs::{Caps, DayLedger, JobError, JobEvent, JobKind, Pause, Runner};
use topslate_media::{Ffmpeg, MediaError, Probe};
use topslate_providers::{ImageSize, Providers};
use topslate_render::Fonts;
use topslate_secrets::Redactor;
use topslate_store::{JobRow, ProjectStore, SpecStatus, StoreError, TranscriptSource};
pub use words::{HeardVideo, TranscribeReport, split_points};

const OPTIONS_SETTING: &str = "options";
/// How captions are written: `script` or `hinglish`.
const CAPTIONS_SETTING: &str = "captions";

/// Choices for one `generate`. The project remembers the last ones used, so a
/// later run without them does the same work.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub voice: String,
    pub language: Option<String>,
    pub image_size: ImageSize,
    pub music: bool,
    /// Ask a transcriber for word timings; otherwise (or when that fails)
    /// they are estimated from the script.
    pub transcribe: bool,
    /// Silence added after a voice before the next scene starts.
    pub pad: Flicks,
    /// What to do when a voice does not say what the script says.
    pub voice_check: VoiceCheck,
    /// The sidecar (a local model) that makes the voices, by its name in `data/sidecars.toml`;
    /// none means the provider's own voice.
    pub voice_provider: Option<String>,
    /// The sidecar that hears the word timings; none means the provider's own.
    pub recogniser: Option<String>,
}

/// What happens when the words heard in a voice differ from the script.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceCheck {
    /// Report the difference; the run still succeeds.
    #[default]
    Warn,
    /// A missing word or a changed number fails that scene.
    Block,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            voice: "Kore".to_string(),
            language: None,
            image_size: ImageSize::K2,
            music: true,
            transcribe: true,
            pad: Flicks::from_millis(300),
            voice_check: VoiceCheck::Warn,
            voice_provider: None,
            recogniser: None,
        }
    }
}

/// The choices a project was last made with, read from its store. For what has to be known before
/// an engine is opened (which sidecar makes the voices).
pub fn remembered_options_in(store: &ProjectStore) -> Result<Option<Options>, PipelineError> {
    let Some(text) = store.setting(OPTIONS_SETTING)? else {
        return Ok(None);
    };
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|e| PipelineError::Data(format!("the project's remembered choices: {e}")))
}

/// How calls are spread out for the provider called `provider`. The spacing in
/// a provider's data file applies only to that provider: stand-ins are not spaced.
pub fn schedule_for(file: &topslate_data::ProviderFile, provider: &str) -> topslate_jobs::Schedule {
    let mut schedule = topslate_jobs::Schedule::at_most(file.max_at_once as usize);
    if provider == file.name {
        schedule.per_minute = [
            (&file.image.model, file.image.requests_per_minute),
            (&file.speech.model, file.speech.requests_per_minute),
            (&file.transcribe.model, file.transcribe.requests_per_minute),
            (&file.music.model, file.music.requests_per_minute),
            (&file.text.model, file.text.requests_per_minute),
        ]
        .into_iter()
        .map(|(model, per_minute)| (model.clone(), per_minute))
        .collect();
    }
    schedule
}

/// What the job runner needs besides the project.
pub struct RunnerParts {
    pub caps: Caps,
    pub ledger: Arc<dyn DayLedger>,
    pub pause: Arc<dyn Pause>,
    pub redactor: Redactor,
}

#[derive(Clone, Debug, Serialize)]
pub struct EstimateLine {
    pub kind: JobKind,
    pub count: u32,
    pub cost: Micros,
}

#[derive(Clone, Debug, Serialize)]
pub struct EstimateReport {
    pub lines: Vec<EstimateLine>,
    pub total: Micros,
    pub seconds: u32,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct GenerateReport {
    pub spent: Micros,
    /// Jobs that ran.
    pub made: u32,
    /// Jobs whose finished result from an earlier run was used.
    pub reused: u32,
    /// Work that failed, by scene (`music` for the music track).
    pub failed: Vec<(SceneId, String)>,
    /// Scenes whose voice was longer than the longest allowed scene.
    pub clamped: Vec<SceneId>,
    pub caption_source: Vec<(SceneId, TranscriptSource)>,
    /// Scenes where the voice did not say what the script says, and how.
    pub voice_checks: Vec<(SceneId, Vec<topslate_core::Mismatch>)>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Status {
    pub title: String,
    pub scenes: u32,
    pub duration: Flicks,
    pub problems: Vec<Problem>,
    pub spent: Micros,
    pub jobs: Vec<JobRow>,
    pub renders: Vec<PathBuf>,
    /// Characters in the script that no bundled font can draw.
    pub uncovered_characters: Vec<char>,
    /// The spec file against the project: `in_sync`, `changed_on_disk`,
    /// `missing`, or `invalid: <why>`.
    pub spec: String,
}

#[derive(Debug, thiserror::Error)]
pub enum PipelineError {
    #[error(
        "this would spend {estimate} with {committed} already spent; the {which} limit is {cap}"
    )]
    NeedsApproval {
        estimate: Micros,
        committed: Micros,
        cap: Micros,
        which: &'static str,
    },
    #[error("the project cannot be rendered yet: {}", .0.iter().map(|p| p.message.as_str()).collect::<Vec<_>>().join(" "))]
    Blocked(Vec<Problem>),
    #[error("cancelled")]
    Cancelled,
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("{0}")]
    Job(String),
    #[error(transparent)]
    Export(#[from] ExportError),
    #[error(transparent)]
    Media(#[from] MediaError),
    #[error("{0}")]
    Data(String),
    #[error("the spec file cannot be used: {0}")]
    SpecInvalid(String),
    /// A file was not taken in; the message says why and what is accepted.
    #[error("{0}")]
    Refused(String),
    #[error("a file operation failed: {0}")]
    Io(#[from] std::io::Error),
}

/// What [`Engine::sync_spec`] did.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SpecSync {
    InSync,
    /// A hand edit was found and applied as one undoable step.
    Applied,
    Missing,
}

impl From<JobError> for PipelineError {
    fn from(error: JobError) -> PipelineError {
        match error {
            JobError::NeedsApproval {
                estimate,
                committed,
                cap,
                which,
            } => PipelineError::NeedsApproval {
                estimate,
                committed,
                cap,
                which,
            },
            JobError::Cancelled => PipelineError::Cancelled,
            JobError::Failed(reason) | JobError::Ledger(reason) => PipelineError::Job(reason),
            JobError::Store(e) => PipelineError::Store(e),
        }
    }
}

pub struct Engine {
    pub(crate) store: Arc<Mutex<ProjectStore>>,
    pub(crate) providers: Providers,
    pub(crate) ffmpeg: Ffmpeg,
    pub(crate) data: Data,
    pub(crate) runner: Runner,
}

impl Engine {
    /// Opens the project in `project_dir`. Jobs that a stopped program left
    /// running go back in the queue.
    pub fn open(
        project_dir: &Path,
        providers: Providers,
        ffmpeg: Ffmpeg,
        data: Data,
        parts: RunnerParts,
    ) -> Result<Engine, PipelineError> {
        let store = Arc::new(Mutex::new(ProjectStore::open(project_dir)?));
        let schedule = schedule_for(&data.gemini, &providers.name);
        let runner = Runner::new(
            store.clone(),
            parts.caps,
            parts.ledger,
            parts.pause,
            parts.redactor,
            schedule,
        );
        runner.resume()?;
        Ok(Engine {
            store,
            providers,
            ffmpeg,
            data,
            runner,
        })
    }

    pub fn events(&self) -> broadcast::Receiver<JobEvent> {
        self.runner.events()
    }

    /// Raises the spend caps for this run.
    pub fn approve_extra(&self, amount: Micros) {
        self.runner.approve_extra(amount);
    }

    /// Stops work that has not started its call yet.
    pub fn cancel(&self) {
        self.runner.cancel();
    }

    /// The choices this project was last made with, if it has been made.
    /// The project's shape.
    pub fn aspect(&self) -> topslate_core::Aspect {
        self.lock().project().aspect
    }

    pub fn remembered_options(&self) -> Result<Option<Options>, PipelineError> {
        remembered_options_in(&self.lock())
    }

    /// The model each capability uses (for `--offline`, which looks for any that is unavailable).
    pub fn models(&self) -> &topslate_providers::Models {
        &self.providers.models
    }

    /// Whether captions are written in Roman letters (Hinglish), as the project last chose.
    pub fn hinglish_captions(&self) -> Result<bool, PipelineError> {
        Ok(self.lock().setting(CAPTIONS_SETTING)?.as_deref() == Some("hinglish"))
    }

    /// Chooses how captions are written, for this render and the next.
    pub fn set_hinglish_captions(&self, hinglish: bool) -> Result<(), PipelineError> {
        let value = if hinglish { "hinglish" } else { "script" };
        Ok(self.lock().set_setting(CAPTIONS_SETTING, value)?)
    }

    /// Records the choices in use, for the next run.
    pub fn remember_options(&self, options: &Options) -> Result<(), PipelineError> {
        let text = serde_json::to_string(options)
            .map_err(|e| PipelineError::Data(format!("the choices cannot be stored: {e}")))?;
        Ok(self.lock().set_setting(OPTIONS_SETTING, &text)?)
    }

    pub(crate) fn lock(&self) -> MutexGuard<'_, ProjectStore> {
        self.store.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Applies one edit at the current revision. An edit that would change
    /// nothing is not an error here: running again must be harmless.
    pub(crate) fn apply(&self, command: Command) -> Result<(), PipelineError> {
        let mut store = self.lock();
        let revision = store.revision();
        match store.apply(command, revision) {
            Ok(_) | Err(StoreError::Edit(EditError::NoChange)) => Ok(()),
            Err(e) => Err(e.into()),
        }
    }

    /// What the helper says about a stored file, remembered in the project.
    pub(crate) fn probe_asset(&self, asset: &AssetHash) -> Result<Probe, PipelineError> {
        let path = {
            let store = self.lock();
            if let Some(json) = store.probe_json(asset)?
                && let Ok(probe) = serde_json::from_str(&json)
            {
                return Ok(probe);
            }
            store.asset_path(asset)
        };
        let path = path.ok_or_else(|| {
            PipelineError::Data(format!("the file {asset} is missing from the project"))
        })?;
        let probe = self.ffmpeg.probe(&path)?;
        let json = serde_json::to_string(&probe).unwrap_or_default();
        self.lock().put_probe_json(asset, &json)?;
        Ok(probe)
    }

    /// Takes a hand edit to the project's `video.spec.md` as the new script,
    /// as one undoable step. Called before any work, so what is made always
    /// follows what the file says. A file that does not parse stops the work.
    pub fn sync_spec(&self) -> Result<SpecSync, PipelineError> {
        let mut store = self.lock();
        match store.spec_status()? {
            SpecStatus::InSync => Ok(SpecSync::InSync),
            SpecStatus::Missing => Ok(SpecSync::Missing),
            SpecStatus::InvalidOnDisk(reason) => Err(PipelineError::SpecInvalid(reason)),
            SpecStatus::ChangedOnDisk => match store.apply_spec_from_disk() {
                Ok(_) => Ok(SpecSync::Applied),
                // The file reads as a spec but asks for footage the project cannot give.
                Err(StoreError::Spec(e)) => Err(PipelineError::SpecInvalid(e.to_string())),
                Err(e) => Err(e.into()),
            },
        }
    }

    pub fn status(&self) -> Result<Status, PipelineError> {
        let (project, spent, jobs, renders_dir) = {
            let store = self.lock();
            (
                store.project().clone(),
                store.committed_spend()?,
                store.jobs()?,
                store.renders_dir(),
            )
        };
        let mut renders: Vec<PathBuf> = std::fs::read_dir(&renders_dir)
            .map(|entries| {
                entries
                    .filter_map(Result::ok)
                    .map(|e| e.path())
                    .filter(|p| {
                        p.extension().is_some_and(|e| e == "mp4")
                            && !p
                                .file_name()
                                .is_some_and(|n| n.to_string_lossy().starts_with('.'))
                    })
                    .collect()
            })
            .unwrap_or_default();
        renders.sort();
        let fonts = Fonts::bundled();
        let script: String = project
            .sequence
            .scenes
            .iter()
            .flat_map(|s| [s.narration.as_str(), s.callout.as_deref().unwrap_or("")])
            .collect::<Vec<_>>()
            .join(" ");
        let spec = match self.lock().spec_status()? {
            SpecStatus::InSync => "in_sync".to_string(),
            SpecStatus::ChangedOnDisk => "changed_on_disk".to_string(),
            SpecStatus::Missing => "missing".to_string(),
            SpecStatus::InvalidOnDisk(reason) => format!("invalid: {reason}"),
        };
        Ok(Status {
            title: project.title.clone(),
            scenes: project.sequence.scenes.len() as u32,
            duration: project.sequence.total_duration(),
            problems: self.problems()?,
            spent,
            jobs,
            renders,
            uncovered_characters: topslate_render::uncovered_characters(&script, &fonts),
            spec,
        })
    }
}
