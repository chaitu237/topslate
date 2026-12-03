use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use serde_json::json;
use topslate_core::Aspect;

use super::Inner;
use super::http::write;
use crate::{
    CallRecord, Estimate, ImageGenerator, ImageRequest, ImageSize, ProviderError, pricing,
};

pub(super) struct Image(pub Arc<Inner>);

#[async_trait]
impl ImageGenerator for Image {
    fn estimate(&self, request: &ImageRequest) -> Estimate {
        self.0.estimate(
            pricing::image(&self.0.file, request.size),
            self.0.file.image.seconds,
        )
    }

    async fn run(&self, request: &ImageRequest, out: &Path) -> Result<CallRecord, ProviderError> {
        let started = Instant::now();
        let model = &self.0.file.image.model;
        let body = json!({
            "model": model,
            "input": [{ "type": "text", "text": request.prompt }],
            "response_format": {
                "type": "image",
                // The only format the documentation lists.
                "mime_type": "image/jpeg",
                "aspect_ratio": match request.aspect { Aspect::Landscape => "16:9", Aspect::Vertical => "9:16" },
                "image_size": match request.size { ImageSize::K1 => "1K", ImageSize::K2 => "2K", ImageSize::K4 => "4K" },
            },
            "store": false,
        });
        let answer = self
            .0
            .interact(&body, true, Duration::from_secs(180))
            .await?;
        let bytes = self.0.media(&answer, "image", "picture").await?;
        write(out, &bytes).await?;
        let cost = pricing::image(&self.0.file, request.size);
        Ok(self.0.record(model, cost, started, &request.prompt_version))
    }
}
