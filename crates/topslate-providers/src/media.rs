//! The slow kinds of making (F3 and F4 of `docs/plan/PROVIDER-FRAMEWORK.md`): video, image edit, lip
//! sync, upscale. A provider is asked to start, is checked until it is ready, and the result is
//! collected; the provider's own id for the job is kept, so a job can be waited for again after the
//! program stops and is never started twice.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use topslate_core::Aspect;
use topslate_data::catalog::Capability;

use crate::{CallRecord, Estimate, ProviderError};

/// What to make.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaRequest {
    pub capability: Capability,
    /// The person's words (may be empty for an upscale or a lip sync).
    pub prompt: String,
    /// By input name (`first_frame`, `last_frame`, `picture`, `video`, `sound`): the file.
    pub inputs: BTreeMap<String, PathBuf>,
    /// The chosen value of each control the model declares (`duration_seconds` = `5`).
    pub choices: BTreeMap<String, String>,
    pub aspect: Aspect,
}

/// What a check says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Poll {
    Waiting,
    Ready,
    Failed(String),
}

/// A provider that makes slowly: started, checked, collected.
#[async_trait]
pub trait MediaMaker: Send + Sync {
    /// The provider's id, as the job record keeps it.
    fn provider(&self) -> &str;
    /// The model used for `capability`.
    fn model(&self, capability: Capability) -> String;
    fn estimate(&self, request: &MediaRequest) -> Estimate;
    /// How long to wait between checks.
    fn poll_every(&self) -> Duration;
    /// When to stop waiting.
    fn give_up_after(&self) -> Duration;
    /// Starts the job; the answer is the provider's own id for it.
    async fn submit(&self, request: &MediaRequest) -> Result<String, ProviderError>;
    async fn poll(&self, remote: &str) -> Result<Poll, ProviderError>;
    /// Writes the result to `to`.
    async fn fetch(&self, remote: &str, to: &Path) -> Result<CallRecord, ProviderError>;
    /// Asks the provider to stop. Most cannot refund what was started.
    async fn cancel(&self, _remote: &str) -> Result<(), ProviderError> {
        Ok(())
    }
}
