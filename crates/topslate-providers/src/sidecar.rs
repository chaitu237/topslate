//! A sidecar (a local model run as a separate program, `topslate-sidecar`) as TopSlate's voice or
//! its recogniser.
//!
//! One sidecar is started when it is first needed and kept for the calls that follow, because a
//! model takes time to load; calls go to it one at a time. A sidecar that hangs or breaks the
//! protocol has been stopped by the time the error comes back, and the next call starts a new one.
//! A local sidecar is free: one that declares a price is refused, so an estimate of nothing is
//! always what is spent.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use topslate_core::{Flicks, Micros, WordCue};
use topslate_sidecar::{Kind, Limits, Sidecar, SidecarError};

use crate::types::{
    CallRecord, Estimate, ProviderError, SpeechRequest, SpeechSynthesizer, TranscribeRequest,
    Transcriber,
};

/// How to run one sidecar.
#[derive(Clone, Debug)]
pub struct SidecarConfig {
    /// The name a person chose it by.
    pub name: String,
    pub program: PathBuf,
    pub args: Vec<String>,
    pub limits: Limits,
    /// For the time shown in an estimate.
    pub seconds_per_audio_minute: f64,
    /// What a person is told when the program cannot be started.
    pub install: String,
    /// The SHA-256 of every model file in the model registry.
    pub known_models: Vec<String>,
    /// The person said a model that is not in the registry may be used, for this run.
    pub allow_unlisted_model: bool,
}

/// The words a voice says in a second, roughly, for guessing how long a recording will be.
const WORDS_PER_SECOND: f64 = 2.5;

struct Shared {
    config: SidecarConfig,
    /// The running sidecar, if one is running. Held while a call is made, so calls take turns.
    running: Mutex<Option<Sidecar>>,
}

fn unusable(config: &SidecarConfig, why: impl std::fmt::Display) -> ProviderError {
    ProviderError::Unsupported(format!(
        "the sidecar `{}` cannot be used: {why}. {}",
        config.name, config.install
    ))
}

/// Starts the sidecar and checks it is what was chosen: of this kind, and free.
fn start(config: &SidecarConfig, kind: Kind) -> Result<Sidecar, ProviderError> {
    let args: Vec<&str> = config.args.iter().map(String::as_str).collect();
    let sidecar = Sidecar::start(&config.program, &args, config.limits.clone())
        .map_err(|e| unusable(config, e))?;
    let hello = sidecar.hello();
    if hello.kind != kind {
        return Err(unusable(
            config,
            format!(
                "it is a `{}` sidecar and a `{}` one is needed",
                kind_name(hello.kind),
                kind_name(kind)
            ),
        ));
    }
    if hello.cost_micros_per_audio_minute != 0 {
        return Err(unusable(
            config,
            "it declares a price, and only free local sidecars are supported",
        ));
    }
    if let Some(model) = &hello.model
        && !config.allow_unlisted_model
        && !config
            .known_models
            .iter()
            .any(|known| known.eq_ignore_ascii_case(&model.sha256))
    {
        return Err(unusable(
            config,
            format!(
                "its model file `{}` is not in the model registry (data/models.toml), so its licence is not known here. `topslate models check FILE` says what a file is; `--allow-unlisted-model` uses it anyway, for one run",
                model.file
            ),
        ));
    }
    Ok(sidecar)
}

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Speech => "speech",
        Kind::Transcribe => "transcribe",
    }
}

impl Shared {
    fn new(config: SidecarConfig) -> Arc<Shared> {
        Arc::new(Shared {
            config,
            running: Mutex::new(None),
        })
    }

    /// Runs `ask` on the sidecar, starting it if need be. A sidecar that was already running and
    /// turns out to have left is started again once; any other failure is the answer.
    fn with<T>(
        &self,
        kind: Kind,
        ask: impl Fn(&mut Sidecar) -> Result<T, SidecarError>,
    ) -> Result<T, ProviderError> {
        let mut running = self.running.lock().unwrap_or_else(|p| p.into_inner());
        let mut fresh = false;
        loop {
            let mut sidecar = match running.take() {
                Some(sidecar) => sidecar,
                None => {
                    fresh = true;
                    start(&self.config, kind)?
                }
            };
            match ask(&mut sidecar) {
                Ok(answer) => {
                    *running = Some(sidecar);
                    return Ok(answer);
                }
                // Its own refusal: it is still there and can be asked again.
                Err(SidecarError::Refused(why)) => {
                    *running = Some(sidecar);
                    return Err(ProviderError::Rejected(format!(
                        "the sidecar `{}` could not do it: {why}",
                        self.config.name
                    )));
                }
                Err(SidecarError::Exited) if !fresh => continue,
                Err(e) => {
                    return Err(ProviderError::BadResponse(format!(
                        "the sidecar `{}` failed: {e}",
                        self.config.name
                    )));
                }
            }
        }
    }

    /// Starts the sidecar if it is not running, and keeps it.
    fn ready(&self, kind: Kind) -> Result<(), ProviderError> {
        let mut running = self.running.lock().unwrap_or_else(|p| p.into_inner());
        if running.is_none() {
            *running = Some(start(&self.config, kind)?);
        }
        Ok(())
    }

    fn record(&self, began: Instant, prompt_version: &str) -> CallRecord {
        CallRecord {
            provider: "sidecar".to_string(),
            model: self.config.name.clone(),
            cost: Micros::ZERO,
            elapsed_ms: u64::try_from(began.elapsed().as_millis()).unwrap_or(u64::MAX),
            prompt_version: prompt_version.to_string(),
        }
    }

    /// Free, and the time the sidecar's entry declares for this much audio.
    fn estimate(&self, audio_seconds: f64) -> Estimate {
        let seconds = (self.config.seconds_per_audio_minute * audio_seconds / 60.0).ceil();
        Estimate {
            cost: Micros::ZERO,
            seconds: seconds.clamp(1.0, 86_400.0) as u32,
        }
    }
}

fn spoken_seconds(text: &str) -> f64 {
    text.split_whitespace().count().max(1) as f64 / WORDS_PER_SECOND
}

fn failed(e: impl std::fmt::Display) -> ProviderError {
    ProviderError::BadResponse(e.to_string())
}

pub struct SidecarSpeech(Arc<Shared>);

pub struct SidecarTranscriber(Arc<Shared>);

impl SidecarSpeech {
    pub fn new(config: SidecarConfig) -> SidecarSpeech {
        SidecarSpeech(Shared::new(config))
    }

    /// Starts the sidecar now and keeps it, so that one that cannot be used is found out before
    /// anything is made.
    pub fn ready(&self) -> Result<(), ProviderError> {
        self.0.ready(Kind::Speech)
    }
}

impl SidecarTranscriber {
    pub fn new(config: SidecarConfig) -> SidecarTranscriber {
        SidecarTranscriber(Shared::new(config))
    }

    /// As `SidecarSpeech::ready`.
    pub fn ready(&self) -> Result<(), ProviderError> {
        self.0.ready(Kind::Transcribe)
    }
}

/// Starts the sidecar, checks that it is of this kind and free, and stops it again. For `doctor`.
/// Says what the sidecar said about itself.
pub fn check(config: &SidecarConfig, kind: Kind) -> Result<String, ProviderError> {
    let mut sidecar = start(config, kind)?;
    sidecar.health().map_err(|e| unusable(config, e))?;
    let hello = sidecar.hello().clone();
    sidecar.shutdown();
    Ok(format!(
        "{} ({}, up to {} MB of memory, about {} s for a minute of audio)",
        hello.name,
        kind_name(hello.kind),
        hello.peak_memory_mb,
        hello.seconds_per_audio_minute
    ))
}

#[async_trait]
impl SpeechSynthesizer for SidecarSpeech {
    fn estimate(&self, request: &SpeechRequest) -> Estimate {
        self.0.estimate(spoken_seconds(&request.text))
    }

    async fn run(&self, request: &SpeechRequest, out: &Path) -> Result<CallRecord, ProviderError> {
        let began = Instant::now();
        let out = std::path::absolute(out).map_err(failed)?;
        // The sidecar writes beside the recording, at a place where nothing is, and the finished
        // file is moved into place: a recording is whole or absent.
        let mut beside = out.clone().into_os_string();
        beside.push(".sidecar.wav");
        let beside = PathBuf::from(beside);
        let (shared, request, place) = (self.0.clone(), request.clone(), beside.clone());
        let made = tokio::task::spawn_blocking(move || {
            let _ = std::fs::remove_file(&place);
            let expected = Duration::from_secs_f64(spoken_seconds(&request.text));
            shared.with(Kind::Speech, |sidecar| {
                sidecar.speech(
                    &request.text,
                    request.language.as_deref(),
                    Some(&request.voice),
                    &place,
                    expected,
                )
            })
        })
        .await
        .map_err(failed)?;
        if let Err(e) = made {
            let _ = std::fs::remove_file(&beside);
            return Err(e);
        }
        std::fs::rename(&beside, &out).map_err(failed)?;
        Ok(self.0.record(began, &request.prompt_version))
    }
}

#[async_trait]
impl Transcriber for SidecarTranscriber {
    fn estimate(&self, request: &TranscribeRequest) -> Estimate {
        self.0
            .estimate(request.length.to_millis().max(0) as f64 / 1000.0)
    }

    async fn run(
        &self,
        request: &TranscribeRequest,
    ) -> Result<(Vec<WordCue>, CallRecord), ProviderError> {
        let began = Instant::now();
        let (shared, request) = (self.0.clone(), request.clone());
        let words = tokio::task::spawn_blocking(move || {
            let length = Duration::from_millis(request.length.to_millis().max(0) as u64);
            shared.with(Kind::Transcribe, |sidecar| {
                sidecar.transcribe(&request.audio, length, request.language.as_deref(), None)
            })
        })
        .await
        .map_err(failed)??;
        let cues = words
            .into_iter()
            .map(|w| WordCue {
                word: w.text,
                start: Flicks::from_millis(i64::try_from(w.start_ms).unwrap_or(i64::MAX)),
                end: Flicks::from_millis(i64::try_from(w.end_ms).unwrap_or(i64::MAX)),
            })
            .collect();
        Ok((cues, self.0.record(began, "")))
    }
}
