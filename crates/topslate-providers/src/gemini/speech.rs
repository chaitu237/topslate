use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use serde_json::json;

use super::Inner;
use super::http::write;
use crate::{CallRecord, Estimate, ProviderError, SpeechRequest, SpeechSynthesizer, pricing};

pub(super) struct Speech(pub Arc<Inner>);

fn words(text: &str) -> usize {
    text.split_whitespace().count()
}

#[async_trait]
impl SpeechSynthesizer for Speech {
    fn estimate(&self, request: &SpeechRequest) -> Estimate {
        self.0.estimate(
            pricing::speech(&self.0.file, words(&request.text)),
            self.0.file.speech.seconds,
        )
    }

    async fn run(&self, request: &SpeechRequest, out: &Path) -> Result<CallRecord, ProviderError> {
        let started = Instant::now();
        let model = &self.0.file.speech.model;
        let body = json!({
            "model": model,
            "input": [{ "type": "user_input", "content": [{ "type": "text", "text": request.text }] }],
            "response_format": { "type": "audio" },
            "generation_config": { "speech_config": [{ "voice": request.voice }] },
            "store": false,
        });
        // The speech documentation's examples do not carry the revision header.
        let answer = self
            .0
            .interact(&body, false, Duration::from_secs(180))
            .await?;
        let bytes = self.0.media(&answer, "audio", "recording").await?;
        write(out, &bytes).await?;
        // Billing is by seconds of audio, which the answer does not state;
        // the recorded cost is the price-file figure for this many words.
        let cost = pricing::speech(&self.0.file, words(&request.text));
        Ok(self.0.record(model, cost, started, &request.prompt_version))
    }
}
