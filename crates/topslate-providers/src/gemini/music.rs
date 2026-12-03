use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use serde_json::json;

use super::Inner;
use super::http::write;
use crate::{CallRecord, Estimate, MusicGenerator, MusicRequest, ProviderError, pricing};

pub(super) struct Music(pub Arc<Inner>);

#[async_trait]
impl MusicGenerator for Music {
    fn estimate(&self, _request: &MusicRequest) -> Estimate {
        self.0
            .estimate(pricing::music(&self.0.file), self.0.file.music.seconds)
    }

    async fn run(&self, request: &MusicRequest, out: &Path) -> Result<CallRecord, ProviderError> {
        let started = Instant::now();
        let model = &self.0.file.music.model;
        let body = json!({
            "model": model,
            "input": request.prompt,
            "response_format": { "type": "audio" },
            "store": false,
        });
        // A full song can take a few minutes.
        let answer = self
            .0
            .interact(&body, true, Duration::from_secs(420))
            .await?;
        let bytes = self.0.media(&answer, "audio", "music track").await?;
        write(out, &bytes).await?;
        Ok(self.0.record(
            model,
            pricing::music(&self.0.file),
            started,
            &request.prompt_version,
        ))
    }
}
