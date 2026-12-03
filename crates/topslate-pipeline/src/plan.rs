//! The jobs a scene needs, described exactly once so that the estimate and
//! the run can never disagree about what has already been done.

use std::path::PathBuf;

use topslate_core::{Aspect, AssetHash, Flicks, Scene};
use topslate_jobs::{JobKind, JobSpec};
use topslate_providers::{ImageRequest, MusicRequest, SpeechRequest, TranscribeRequest};

use crate::{Engine, Options};

pub(crate) const SPEECH_PROMPT_VERSION: &str = "speech.v1";
pub(crate) const TRANSCRIBE_PROMPT_VERSION: &str = "transcribe.v1";

pub(crate) struct ScenePlan {
    pub image: JobSpec,
    pub image_request: ImageRequest,
    pub speech: Option<(JobSpec, SpeechRequest)>,
}

pub(crate) fn request_json<T: serde::Serialize>(request: &T) -> serde_json::Value {
    serde_json::to_value(request).unwrap_or_default()
}

impl Engine {
    pub(crate) fn plan_scene(
        &self,
        scene: &Scene,
        options: &Options,
        thesis: &str,
        aspect: Aspect,
    ) -> ScenePlan {
        let prompt = self.data.prompts.image.fill(&[
            ("thesis", thesis),
            ("title", &scene.title),
            ("narration", &scene.narration),
            ("style", &scene.style),
            ("camera", &scene.camera_rig),
        ]);
        let image_request = ImageRequest {
            prompt,
            aspect,
            size: options.image_size,
            prompt_version: self.data.prompts.image.version.clone(),
        };
        let image = JobSpec {
            kind: JobKind::Image,
            provider: self.providers.name.clone(),
            model: self.providers.models.image.clone(),
            prompt_version: image_request.prompt_version.clone(),
            request: request_json(&image_request),
            estimate: self.providers.image.estimate(&image_request),
        };

        let speech = (!scene.narration.trim().is_empty()).then(|| {
            let request = SpeechRequest {
                text: scene.narration.clone(),
                voice: options.voice.clone(),
                language: options.language.clone(),
                prompt_version: SPEECH_PROMPT_VERSION.to_string(),
            };
            let spec = JobSpec {
                kind: JobKind::Speech,
                provider: self.providers.name.clone(),
                model: self.providers.models.speech.clone(),
                prompt_version: request.prompt_version.clone(),
                request: request_json(&request),
                estimate: self.providers.speech.estimate(&request),
            };
            (spec, request)
        });
        ScenePlan {
            image,
            image_request,
            speech,
        }
    }

    pub(crate) fn transcribe_spec(
        &self,
        voice: &AssetHash,
        length: Flicks,
        language: &Option<String>,
    ) -> JobSpec {
        // The audio's location is not part of the request: it differs from
        // project to project, and the recording is already named by its hash.
        let estimate = self.providers.transcriber.estimate(&TranscribeRequest {
            audio: PathBuf::new(),
            length,
            language: language.clone(),
        });
        JobSpec {
            kind: JobKind::Transcribe,
            provider: self.providers.name.clone(),
            model: self.providers.models.transcribe.clone(),
            prompt_version: TRANSCRIBE_PROMPT_VERSION.to_string(),
            request: serde_json::json!({ "voice": voice.as_str(), "language": language }),
            estimate,
        }
    }

    pub(crate) fn music_plan(&self, title: &str, thesis: &str) -> (JobSpec, MusicRequest) {
        let request = MusicRequest {
            prompt: self
                .data
                .prompts
                .music
                .fill(&[("title", title), ("thesis", thesis)]),
            prompt_version: self.data.prompts.music.version.clone(),
        };
        let spec = JobSpec {
            kind: JobKind::Music,
            provider: self.providers.name.clone(),
            model: self.providers.models.music.clone(),
            prompt_version: request.prompt_version.clone(),
            request: request_json(&request),
            estimate: self.providers.music.estimate(&request),
        };
        (spec, request)
    }
}
