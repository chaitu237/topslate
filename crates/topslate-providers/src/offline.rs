//! Providers for `--offline`: every capability is "not available offline". Nothing here can open a
//! connection. A capability is made local by putting something else in its place (own pictures,
//! own recordings, a sidecar, a text server on this computer); the command looks at what is still
//! one of these before anything is made, and refuses, naming each.

use std::path::Path;
use std::sync::Arc;

use async_trait::async_trait;
use topslate_core::{Micros, WordCue};

use crate::types::{
    CallRecord, Estimate, ImageGenerator, ImageRequest, Models, MusicGenerator, MusicRequest,
    ProviderError, Providers, Research, ResearchRequest, Researcher, SpeechRequest,
    SpeechSynthesizer, TextGenerator, TextRequest, TranscribeRequest, Transcriber,
};

/// The model name of a capability that is not available offline.
pub const UNAVAILABLE: &str = "offline-unavailable";

struct Unavailable(&'static str);

impl Unavailable {
    fn refuse(&self) -> ProviderError {
        ProviderError::Unsupported(format!("{} is not available with --offline", self.0))
    }
}

const NOTHING: Estimate = Estimate {
    cost: Micros::ZERO,
    seconds: 0,
};

#[async_trait]
impl ImageGenerator for Unavailable {
    fn estimate(&self, _: &ImageRequest) -> Estimate {
        NOTHING
    }
    async fn run(&self, _: &ImageRequest, _: &Path) -> Result<CallRecord, ProviderError> {
        Err(self.refuse())
    }
}

#[async_trait]
impl SpeechSynthesizer for Unavailable {
    fn estimate(&self, _: &SpeechRequest) -> Estimate {
        NOTHING
    }
    async fn run(&self, _: &SpeechRequest, _: &Path) -> Result<CallRecord, ProviderError> {
        Err(self.refuse())
    }
}

#[async_trait]
impl Transcriber for Unavailable {
    fn estimate(&self, _: &TranscribeRequest) -> Estimate {
        NOTHING
    }
    async fn run(
        &self,
        _: &TranscribeRequest,
    ) -> Result<(Vec<WordCue>, CallRecord), ProviderError> {
        Err(self.refuse())
    }
}

#[async_trait]
impl MusicGenerator for Unavailable {
    fn estimate(&self, _: &MusicRequest) -> Estimate {
        NOTHING
    }
    async fn run(&self, _: &MusicRequest, _: &Path) -> Result<CallRecord, ProviderError> {
        Err(self.refuse())
    }
}

#[async_trait]
impl Researcher for Unavailable {
    fn estimate(&self, _: &ResearchRequest) -> Estimate {
        NOTHING
    }
    async fn run(&self, _: &ResearchRequest) -> Result<(Research, CallRecord), ProviderError> {
        Err(self.refuse())
    }
}

#[async_trait]
impl TextGenerator for Unavailable {
    fn estimate(&self, _: &TextRequest) -> Estimate {
        NOTHING
    }
    async fn run(&self, _: &TextRequest) -> Result<(serde_json::Value, CallRecord), ProviderError> {
        Err(self.refuse())
    }
}

/// Every capability unavailable.
pub fn providers() -> Providers {
    let unavailable = || UNAVAILABLE.to_string();
    Providers {
        name: "offline".to_string(),
        models: Models {
            image: unavailable(),
            speech: unavailable(),
            transcribe: unavailable(),
            music: unavailable(),
            research: unavailable(),
            text: unavailable(),
        },
        image: Arc::new(Unavailable("drawing pictures")),
        speech: Arc::new(Unavailable("making voices")),
        transcriber: Arc::new(Unavailable("hearing word timings")),
        music: Arc::new(Unavailable("making music")),
        researcher: Arc::new(Unavailable("research")),
        text: Arc::new(Unavailable("writing the script")),
        media: None,
    }
}
