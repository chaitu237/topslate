//! One free-standing generation: a picture, a voice or a music track from the person's own words
//! (`topslate make`, the Generate screen). It goes through the same job runner, estimate and spend
//! check as a scene's work, and the result is kept as an asset of the project, so it is in the
//! project's history and spending. A request asked for before is reused, and costs nothing.

use std::path::PathBuf;

use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::Arc;
use topslate_core::{Aspect, AssetHash, Micros};
use topslate_jobs::{JobKind, JobSpec};

use topslate_data::catalog::Capability;
use topslate_jobs::Done;
use topslate_media::MediaKind;
use topslate_providers::{
    ImageRequest, ImageSize, MediaMaker, MediaRequest, MusicRequest, ProviderError, SpeechRequest,
};
use topslate_store::AssetOrigin;

use crate::plan::{SPEECH_PROMPT_VERSION, request_json};
use crate::{Engine, PipelineError};

/// The person's own words go to the model as they are, with no template around them.
pub const DIRECT_PROMPT_VERSION: &str = "direct.v1";

/// The most characters of a prompt or of words to be spoken.
const PROMPT_MAX: usize = 4_000;

/// What to make.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OneOff {
    Picture {
        prompt: String,
        aspect: Aspect,
        size: ImageSize,
    },
    Voice {
        text: String,
        voice: String,
        language: Option<String>,
    },
    Music {
        prompt: String,
    },
    /// Made slowly at a provider: started, checked, collected (E12b).
    Video {
        prompt: String,
        first_frame: Option<PathBuf>,
        last_frame: Option<PathBuf>,
        duration_seconds: u32,
        aspect: Aspect,
    },
    ImageEdit {
        prompt: String,
        picture: PathBuf,
    },
    Lipsync {
        video: PathBuf,
        sound: PathBuf,
    },
    /// A picture or a video, made larger.
    Upscale {
        media: PathBuf,
    },
}

/// What was made.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MadeReport {
    /// `picture`, `voice` or `music`.
    pub kind: &'static str,
    pub asset: String,
    pub file: PathBuf,
    /// The price asked first (nothing when an earlier result was reused).
    pub estimate: Micros,
    pub spent: Micros,
    pub reused: bool,
}

enum Request {
    Picture(ImageRequest),
    Voice(SpeechRequest),
    Music(MusicRequest),
}

impl OneOff {
    fn words(&self) -> &str {
        match self {
            OneOff::Picture { prompt, .. } | OneOff::Music { prompt } => prompt,
            OneOff::Voice { text, .. } => text,
            OneOff::Video { prompt, .. } | OneOff::ImageEdit { prompt, .. } => prompt,
            OneOff::Lipsync { .. } | OneOff::Upscale { .. } => "",
        }
    }

    fn kind(&self) -> &'static str {
        match self {
            OneOff::Picture { .. } => "picture",
            OneOff::Voice { .. } => "voice",
            OneOff::Music { .. } => "music",
            OneOff::Video { .. } => "video",
            OneOff::ImageEdit { .. } => "image-edit",
            OneOff::Lipsync { .. } => "lipsync",
            OneOff::Upscale { .. } => "upscale",
        }
    }

    fn slow(&self) -> bool {
        matches!(
            self,
            OneOff::Video { .. }
                | OneOff::ImageEdit { .. }
                | OneOff::Lipsync { .. }
                | OneOff::Upscale { .. }
        )
    }
}

impl Engine {
    fn one_off_plan(&self, what: &OneOff) -> Result<(JobSpec, Request), PipelineError> {
        if what.slow() {
            return Err(PipelineError::Refused(format!(
                "a {} is made slowly, not in one call",
                what.kind()
            )));
        }
        let words = what.words().trim();
        if words.is_empty() {
            return Err(PipelineError::Refused(format!(
                "there is nothing to make the {} from: give words",
                what.kind()
            )));
        }
        if words.chars().count() > PROMPT_MAX {
            return Err(PipelineError::Refused(format!(
                "the words are longer than {PROMPT_MAX} characters"
            )));
        }
        let providers = &self.providers;
        Ok(match what {
            OneOff::Picture { aspect, size, .. } => {
                let request = ImageRequest {
                    prompt: words.to_string(),
                    aspect: *aspect,
                    size: *size,
                    prompt_version: DIRECT_PROMPT_VERSION.to_string(),
                };
                let spec = JobSpec {
                    kind: JobKind::Image,
                    provider: providers.name.clone(),
                    model: providers.models.image.clone(),
                    prompt_version: request.prompt_version.clone(),
                    request: request_json(&request),
                    estimate: providers.image.estimate(&request),
                };
                (spec, Request::Picture(request))
            }
            OneOff::Voice {
                voice, language, ..
            } => {
                let request = SpeechRequest {
                    text: words.to_string(),
                    voice: voice.clone(),
                    language: language.clone(),
                    prompt_version: SPEECH_PROMPT_VERSION.to_string(),
                };
                let spec = JobSpec {
                    kind: JobKind::Speech,
                    provider: providers.name.clone(),
                    model: providers.models.speech.clone(),
                    prompt_version: request.prompt_version.clone(),
                    request: request_json(&request),
                    estimate: providers.speech.estimate(&request),
                };
                (spec, Request::Voice(request))
            }
            OneOff::Video { .. }
            | OneOff::ImageEdit { .. }
            | OneOff::Lipsync { .. }
            | OneOff::Upscale { .. } => unreachable!("refused above"),
            OneOff::Music { .. } => {
                let request = MusicRequest {
                    prompt: words.to_string(),
                    prompt_version: DIRECT_PROMPT_VERSION.to_string(),
                };
                let spec = JobSpec {
                    kind: JobKind::Music,
                    provider: providers.name.clone(),
                    model: providers.models.music.clone(),
                    prompt_version: request.prompt_version.clone(),
                    request: request_json(&request),
                    estimate: providers.music.estimate(&request),
                };
                (spec, Request::Music(request))
            }
        })
    }

    /// What making `what` would cost now: nothing when the same request was made before.
    pub fn make_price(&self, what: &OneOff) -> Result<Micros, PipelineError> {
        if what.slow() {
            // Priced from the request as given; a request made before may then cost less, never more.
            let (maker, request, _) = self.slow_request(what, false)?;
            return Ok(maker.estimate(&request).cost);
        }
        let (spec, _) = self.one_off_plan(what)?;
        Ok(if self.finished(&spec)?.is_some() {
            Micros::ZERO
        } else {
            spec.estimate.cost
        })
    }

    /// Makes `what`, after the spend check, and keeps the file in the project.
    pub async fn make(&self, what: &OneOff) -> Result<MadeReport, PipelineError> {
        if what.slow() {
            return self.make_slow(what).await;
        }
        let price = self.make_price(what)?;
        if price > Micros::ZERO {
            self.runner.check_budget(price)?;
        }
        let (spec, request) = self.one_off_plan(what)?;
        let outcome = match &request {
            Request::Picture(r) => self.runner.run(spec, || self.fetch_image(r)).await?,
            Request::Voice(r) => self.runner.run(spec, || self.fetch_speech(r)).await?,
            Request::Music(r) => self.runner.run(spec, || self.fetch_music(r)).await?,
        };
        let hash = outcome.result["asset"]
            .as_str()
            .and_then(AssetHash::parse)
            .ok_or_else(|| PipelineError::Job("a finished job did not name its file".into()))?;
        let file = self.lock().asset_path(&hash).ok_or_else(|| {
            PipelineError::Job("the file that was made is not in the project".into())
        })?;
        Ok(MadeReport {
            kind: what.kind(),
            asset: hash.as_str().to_string(),
            file,
            estimate: price,
            spent: outcome.cost,
            reused: outcome.reused,
        })
    }
}

impl Engine {
    /// The slow maker, and the request with each input file in place: copied into the project when
    /// `bring_in` (so the job never depends on files elsewhere), else read where it is (for a price).
    #[allow(clippy::type_complexity)]
    fn slow_request(
        &self,
        what: &OneOff,
        bring_in: bool,
    ) -> Result<(Arc<dyn MediaMaker>, MediaRequest, BTreeMap<String, String>), PipelineError> {
        let maker = self.providers.media.clone().ok_or_else(|| {
            PipelineError::Refused(format!(
                "the provider in use makes no {}; the free placeholders do (--stand-in)",
                what.kind()
            ))
        })?;
        let (capability, prompt, given, choices, aspect): (_, String, Vec<(&str, &PathBuf)>, _, _) =
            match what {
                OneOff::Video {
                    prompt,
                    first_frame,
                    last_frame,
                    duration_seconds,
                    aspect,
                } => {
                    let mut given = Vec::new();
                    if let Some(f) = first_frame {
                        given.push(("first_frame", f));
                    }
                    if let Some(f) = last_frame {
                        given.push(("last_frame", f));
                    }
                    let choices = BTreeMap::from([(
                        "duration_seconds".to_string(),
                        duration_seconds.to_string(),
                    )]);
                    (Capability::Video, prompt.clone(), given, choices, *aspect)
                }
                OneOff::ImageEdit { prompt, picture } => (
                    Capability::ImageEdit,
                    prompt.clone(),
                    vec![("picture", picture)],
                    BTreeMap::new(),
                    self.aspect(),
                ),
                OneOff::Lipsync { video, sound } => (
                    Capability::Lipsync,
                    String::new(),
                    vec![("video", video), ("sound", sound)],
                    BTreeMap::new(),
                    self.aspect(),
                ),
                OneOff::Upscale { media } => {
                    let probe = self.ffmpeg.probe(media).map_err(|e| {
                        PipelineError::Refused(format!(
                            "the file to upscale could not be read: {e}"
                        ))
                    })?;
                    let name = match probe.kind {
                        MediaKind::Still => "picture",
                        MediaKind::Video => "video",
                        MediaKind::Audio => {
                            return Err(PipelineError::Refused(
                                "a sound cannot be upscaled; give a picture or a video".into(),
                            ));
                        }
                    };
                    (
                        Capability::Upscale,
                        String::new(),
                        vec![(name, media)],
                        BTreeMap::new(),
                        self.aspect(),
                    )
                }
                _ => unreachable!("only the slow kinds come here"),
            };
        if prompt.chars().count() > PROMPT_MAX {
            return Err(PipelineError::Refused(format!(
                "the words are longer than {PROMPT_MAX} characters"
            )));
        }
        let mut inputs = BTreeMap::new();
        let mut hashes = BTreeMap::new();
        for (name, file) in given {
            if bring_in {
                let mut store = self.lock();
                let hash = store
                    .import_asset(
                        file,
                        AssetOrigin::Imported {
                            original_path: file.display().to_string(),
                        },
                    )
                    .map_err(|e| {
                        PipelineError::Refused(format!(
                            "{} could not be taken in: {e}",
                            file.display()
                        ))
                    })?;
                let kept = store.asset_path(&hash).ok_or_else(|| {
                    PipelineError::Job("a file taken in is not in the project".into())
                })?;
                hashes.insert(name.to_string(), hash.as_str().to_string());
                inputs.insert(name.to_string(), kept);
            } else {
                inputs.insert(name.to_string(), file.clone());
            }
        }
        Ok((
            maker,
            MediaRequest {
                capability,
                prompt: prompt.trim().to_string(),
                inputs,
                choices,
                aspect,
            },
            hashes,
        ))
    }

    async fn make_slow(&self, what: &OneOff) -> Result<MadeReport, PipelineError> {
        let price = self.make_price(what)?;
        if price > Micros::ZERO {
            self.runner.check_budget(price)?;
        }
        let (maker, request, hashes) = self.slow_request(what, true)?;
        let expect = match (request.capability, request.inputs.contains_key("picture")) {
            (Capability::ImageEdit, _) | (Capability::Upscale, true) => MediaKind::Still,
            _ => MediaKind::Video,
        };
        let kind = match request.capability {
            Capability::Video => JobKind::Video,
            Capability::ImageEdit => JobKind::ImageEdit,
            Capability::Lipsync => JobKind::Lipsync,
            _ => JobKind::Upscale,
        };
        let spec = JobSpec {
            kind,
            provider: maker.provider().to_string(),
            model: maker.model(request.capability),
            prompt_version: DIRECT_PROMPT_VERSION.to_string(),
            // Inputs by their hash, so the same request is known again wherever its files were.
            request: serde_json::json!({
                "capability": request.capability,
                "prompt": request.prompt,
                "inputs": hashes,
                "choices": request.choices,
                "aspect": request.aspect,
                "expect": if expect == MediaKind::Still { "still" } else { "video" },
            }),
            estimate: maker.estimate(&request),
        };
        let outcome = self
            .runner
            .run_slow(
                spec,
                || maker.submit(&request),
                |remote| {
                    let maker = maker.clone();
                    async move { maker.poll(&remote).await }
                },
                |remote| self.collect(maker.clone(), remote, expect),
                maker.poll_every(),
                maker.give_up_after(),
            )
            .await?;
        self.report(what.kind(), price, &outcome)
    }

    async fn collect(
        &self,
        maker: Arc<dyn MediaMaker>,
        remote: String,
        expect: MediaKind,
    ) -> Result<Done, ProviderError> {
        let file = self.incoming_file()?;
        let record = maker.fetch(&remote, &file).await;
        self.keep(file, record, expect, "file")
    }

    fn report(
        &self,
        kind: &'static str,
        price: Micros,
        outcome: &topslate_jobs::Outcome,
    ) -> Result<MadeReport, PipelineError> {
        let hash = outcome.result["asset"]
            .as_str()
            .and_then(AssetHash::parse)
            .ok_or_else(|| PipelineError::Job("a finished job did not name its file".into()))?;
        let file = self.lock().asset_path(&hash).ok_or_else(|| {
            PipelineError::Job("the file that was made is not in the project".into())
        })?;
        Ok(MadeReport {
            kind,
            asset: hash.as_str().to_string(),
            file,
            estimate: price,
            spent: outcome.cost,
            reused: outcome.reused,
        })
    }

    /// Finishes the jobs a stopped program left started at the provider in use: each is waited for
    /// and collected, never started again. A job started at another provider is left as it is.
    pub async fn resume_waiting(&self) -> Result<Vec<MadeReport>, PipelineError> {
        let Some(maker) = self.providers.media.clone() else {
            return Ok(Vec::new());
        };
        let waiting = self.lock().submitted_jobs()?;
        let mut made = Vec::new();
        for row in waiting {
            if row.provider != maker.provider() {
                continue;
            }
            let request: serde_json::Value =
                serde_json::from_str(&row.request_json).unwrap_or_default();
            let expect = if request["expect"] == "still" {
                MediaKind::Still
            } else {
                MediaKind::Video
            };
            let kind = match row.kind.as_str() {
                "image_edit" => "image-edit",
                "lipsync" => "lipsync",
                "upscale" => "upscale",
                _ => "video",
            };
            let estimate = row.estimated;
            let outcome = self
                .runner
                .resume_slow(
                    row,
                    |remote| {
                        let maker = maker.clone();
                        async move { maker.poll(&remote).await }
                    },
                    |remote| self.collect(maker.clone(), remote, expect),
                    maker.poll_every(),
                    maker.give_up_after(),
                )
                .await?;
            made.push(self.report(kind, estimate, &outcome)?);
        }
        Ok(made)
    }
}
