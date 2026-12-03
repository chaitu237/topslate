use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use topslate_core::{Aspect, Flicks, Micros, WordCue};

/// What a request is expected to cost and take.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Estimate {
    pub cost: Micros,
    pub seconds: u32,
}

/// What a finished call cost, and enough to reproduce it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallRecord {
    pub provider: String,
    pub model: String,
    pub cost: Micros,
    pub elapsed_ms: u64,
    pub prompt_version: String,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ProviderError {
    #[error("the connection failed: {0}")]
    Network(String),
    #[error("the provider asked to slow down")]
    RateLimited { retry_after: Option<Duration> },
    #[error("the provider is busy: {0}")]
    ServerBusy(String),
    #[error("the provider refused the request: {0}")]
    Rejected(String),
    #[error("the request was not accepted: {0}")]
    BadRequest(String),
    #[error("the API key was not accepted")]
    Auth,
    #[error("the provider's answer could not be used: {0}")]
    BadResponse(String),
    #[error("a call to {0} was stopped: it is not a host this provider uses")]
    HostNotAllowed(String),
    #[error("not available: {0}")]
    Unsupported(String),
}

impl ProviderError {
    /// Worth trying again after a wait. A refusal or a bad request will get
    /// the same answer however often it is sent.
    pub fn retryable(&self) -> bool {
        matches!(
            self,
            ProviderError::Network(_)
                | ProviderError::RateLimited { .. }
                | ProviderError::ServerBusy(_)
        )
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImageSize {
    K1,
    K2,
    K4,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageRequest {
    pub prompt: String,
    pub aspect: Aspect,
    pub size: ImageSize,
    pub prompt_version: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpeechRequest {
    pub text: String,
    pub voice: String,
    pub language: Option<String>,
    pub prompt_version: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TranscribeRequest {
    pub audio: PathBuf,
    pub length: Flicks,
    pub language: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusicRequest {
    pub prompt: String,
    pub prompt_version: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResearchRequest {
    pub topic: String,
    pub thesis: String,
    /// The finished wording sent to the model (from `data/prompts`).
    pub prompt: String,
    pub prompt_version: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    pub title: String,
    pub url: String,
}

/// A statement from research. One with no sources is shown as unsourced.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claim {
    pub text: String,
    pub sources: Vec<Source>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Research {
    pub summary: String,
    pub claims: Vec<Claim>,
}

/// A request for text that must fit a JSON schema.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextRequest {
    pub prompt: String,
    pub schema: serde_json::Value,
    pub prompt_version: String,
}

#[async_trait]
pub trait ImageGenerator: Send + Sync {
    fn estimate(&self, request: &ImageRequest) -> Estimate;
    /// Writes the picture to `out`.
    async fn run(&self, request: &ImageRequest, out: &Path) -> Result<CallRecord, ProviderError>;
}

#[async_trait]
pub trait SpeechSynthesizer: Send + Sync {
    fn estimate(&self, request: &SpeechRequest) -> Estimate;
    /// Writes the recording to `out`.
    async fn run(&self, request: &SpeechRequest, out: &Path) -> Result<CallRecord, ProviderError>;
}

#[async_trait]
pub trait Transcriber: Send + Sync {
    fn estimate(&self, request: &TranscribeRequest) -> Estimate;
    /// Word timings measured from the start of the recording.
    async fn run(
        &self,
        request: &TranscribeRequest,
    ) -> Result<(Vec<WordCue>, CallRecord), ProviderError>;
}

#[async_trait]
pub trait MusicGenerator: Send + Sync {
    fn estimate(&self, request: &MusicRequest) -> Estimate;
    /// Writes the track to `out`.
    async fn run(&self, request: &MusicRequest, out: &Path) -> Result<CallRecord, ProviderError>;
}

#[async_trait]
pub trait Researcher: Send + Sync {
    fn estimate(&self, request: &ResearchRequest) -> Estimate;
    async fn run(&self, request: &ResearchRequest)
    -> Result<(Research, CallRecord), ProviderError>;
}

#[async_trait]
pub trait TextGenerator: Send + Sync {
    fn estimate(&self, request: &TextRequest) -> Estimate;
    async fn run(
        &self,
        request: &TextRequest,
    ) -> Result<(serde_json::Value, CallRecord), ProviderError>;
}

/// The model each capability uses. Part of a job's identity: the same
/// request to a different model is a different job.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Models {
    pub image: String,
    pub speech: String,
    pub transcribe: String,
    pub music: String,
    pub research: String,
    pub text: String,
}

/// One provider's set of capabilities.
#[derive(Clone)]
pub struct Providers {
    pub name: String,
    pub models: Models,
    pub image: Arc<dyn ImageGenerator>,
    pub speech: Arc<dyn SpeechSynthesizer>,
    pub transcriber: Arc<dyn Transcriber>,
    pub music: Arc<dyn MusicGenerator>,
    pub researcher: Arc<dyn Researcher>,
    pub text: Arc<dyn TextGenerator>,
    /// What makes video, picture edits, lip sync and upscales, slowly; `None` when this provider
    /// makes none of them (a real one needs the owner's yes: F7).
    pub media: Option<Arc<dyn crate::MediaMaker>>,
}
