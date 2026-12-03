//! Gemini, through Google's Interactions API, as described in
//! `docs/provider-notes/gemini.md`.
//!
//! Everything a call needs comes from the provider file: model names,
//! prices, the one host calls may go to. The key is sent in a header, never
//! in a URL, never logged, and never follows a redirect to another host.

mod http;
mod image;
mod models;
pub use models::{MissingModel, ModelReport};
mod music;
mod speech;
mod text;
pub(crate) use text::{claims_from, summary_of};
mod transcribe;

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use topslate_data::ProviderFile;
use topslate_secrets::{Redactor, Secret};
use url::Url;

use crate::{CallRecord, Estimate, Models, ProviderError, Providers};

/// The name the API key is kept under in the Keychain.
pub const KEY_NAME: &str = "gemini_api_key";

struct Inner {
    http: reqwest::Client,
    base: Url,
    allowed_host: String,
    file: ProviderFile,
    key: Secret,
    redactor: Redactor,
}

#[derive(Clone)]
pub struct Gemini {
    inner: Arc<Inner>,
}

impl fmt::Debug for Gemini {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Gemini")
            .field("host", &self.inner.allowed_host)
            .finish_non_exhaustive()
    }
}

impl Gemini {
    /// `base_url` is for tests; normally calls go to the host in `file`.
    pub fn new(
        file: ProviderFile,
        key: Secret,
        base_url: Option<Url>,
    ) -> Result<Gemini, ProviderError> {
        let base = match base_url {
            Some(url) => url,
            None => Url::parse(&format!("https://{}/", file.host)).map_err(|e| {
                ProviderError::BadRequest(format!("the provider host is not valid: {e}"))
            })?,
        };
        let allowed_host = base
            .host_str()
            .ok_or_else(|| ProviderError::BadRequest("the provider address has no host".into()))?
            .to_string();
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("studio")
            .connect_timeout(Duration::from_secs(15))
            .build()
            .map_err(|e| ProviderError::Network(format!("the HTTP client could not start: {e}")))?;
        let mut redactor = Redactor::default();
        redactor.register(&key);
        Ok(Gemini {
            inner: Arc::new(Inner {
                http,
                base,
                allowed_host,
                file,
                key,
                redactor,
            }),
        })
    }

    /// Sends one Interactions request and returns the interaction as JSON, with every rule that keeps
    /// the key safe (the one host, no redirects, the key in a header, errors mapped with the key
    /// removed). The status is left for the caller to judge. For callers that speak more of the API
    /// than TopSlate's own jobs do, such as the agent's tool calling.
    pub async fn interact_json(
        &self,
        body: &serde_json::Value,
        revision: bool,
        timeout: Duration,
    ) -> Result<serde_json::Value, ProviderError> {
        self.inner.interact_unchecked(body, revision, timeout).await
    }

    /// The text model in use, as Google names it.
    pub fn text_model_name(&self) -> &str {
        &self.inner.file.text.model
    }

    /// What a call that used these tokens cost at the text model's prices, rounded up.
    pub fn text_cost(&self, tokens_in: u64, tokens_out: u64) -> topslate_core::Micros {
        crate::pricing::text_tokens(&self.inner.file, tokens_in, tokens_out)
    }

    pub fn providers(self) -> Providers {
        let file = &self.inner.file;
        let models = Models {
            image: file.image.model.clone(),
            speech: file.speech.model.clone(),
            transcribe: file.transcribe.model.clone(),
            music: file.music.model.clone(),
            research: file.text.model.clone(),
            text: file.text.model.clone(),
        };
        let inner = self.inner;
        Providers {
            name: "gemini".to_string(),
            models,
            image: Arc::new(image::Image(inner.clone())),
            speech: Arc::new(speech::Speech(inner.clone())),
            transcriber: Arc::new(transcribe::Transcribe(inner.clone())),
            music: Arc::new(music::Music(inner.clone())),
            researcher: Arc::new(text::Grounded(inner.clone())),
            text: Arc::new(text::Structured(inner.clone())),
            // Gemini's video and the rest are not in the program yet (F7: the owner's yes).
            media: None,
        }
    }
}

impl Inner {
    fn record(
        &self,
        model: &str,
        cost: topslate_core::Micros,
        started: std::time::Instant,
        prompt_version: &str,
    ) -> CallRecord {
        CallRecord {
            provider: "gemini".to_string(),
            model: model.to_string(),
            cost,
            elapsed_ms: started.elapsed().as_millis() as u64,
            prompt_version: prompt_version.to_string(),
        }
    }

    fn estimate(&self, cost: topslate_core::Micros, seconds: u32) -> Estimate {
        Estimate { cost, seconds }
    }
}
