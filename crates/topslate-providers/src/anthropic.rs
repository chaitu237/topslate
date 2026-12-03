//! Anthropic's Messages API: where it is, how the key travels, what a failure means. The address,
//! the version header, the models and the prices come from `data/providers/anthropic.toml`; what is
//! said in the messages is the caller's (the agent's adapter).
//!
//! The key goes in the `x-api-key` header, never in a URL or a log, and only to the host in the data
//! file or to this computer. Redirects are never followed. Written from the documentation read on
//! 2026-11-14 (`docs/provider-notes/anthropic.md`).

use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use topslate_core::Micros;
use topslate_data::{AnthropicFile, TextModel, check_base_url};
use topslate_secrets::{Redactor, Secret};
use url::Url;

use crate::{ProviderError, pricing};

/// The largest answer that is read: text is a few kilobytes.
const MAX_ANSWER: usize = 16 * 1024 * 1024;
/// Most pages of the model list that are read.
const MAX_PAGES: usize = 20;

struct Inner {
    http: reqwest::Client,
    base: Url,
    version: String,
    max_tokens: u32,
    models: Vec<TextModel>,
    model: TextModel,
    key: Secret,
    redactor: Redactor,
}

#[derive(Clone)]
pub struct Anthropic {
    inner: Arc<Inner>,
}

impl Anthropic {
    /// `model` names one of the file's models; the first is used when it is `None`. `base_url`
    /// replaces the file's address (for tests, or a local gateway); the key is only ever sent to the
    /// file's host or to this computer.
    pub fn new(
        file: AnthropicFile,
        model: Option<&str>,
        key: Secret,
        base_url: Option<Url>,
    ) -> Result<Anthropic, ProviderError> {
        let chosen = match model {
            None => file.models.first(),
            Some(name) => file.models.iter().find(|m| m.model == name),
        }
        .cloned()
        .ok_or_else(|| {
            ProviderError::BadRequest(format!(
                "`{}` is not an Anthropic model this program has a price for; it has: {}",
                model.unwrap_or_default(),
                file.models
                    .iter()
                    .map(|m| m.model.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ))
        })?;
        let own = Url::parse(&file.base_url)
            .map_err(|e| ProviderError::BadRequest(format!("the address is not valid: {e}")))?;
        let base = match base_url {
            Some(url) => {
                let here = matches!(
                    url.host_str(),
                    Some("localhost" | "127.0.0.1" | "[::1]" | "::1")
                );
                if !here && url.host_str() != own.host_str() {
                    return Err(ProviderError::BadRequest(format!(
                        "the address `{url}` is not the one in the data file and is not on this computer, so the key would not be sent there"
                    )));
                }
                url
            }
            None => own,
        };
        check_base_url(base.as_str()).map_err(ProviderError::BadRequest)?;
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("studio")
            .connect_timeout(Duration::from_secs(15))
            .build()
            .map_err(|e| ProviderError::Network(format!("the HTTP client could not start: {e}")))?;
        let mut redactor = Redactor::default();
        redactor.register(&key);
        Ok(Anthropic {
            inner: Arc::new(Inner {
                http,
                base,
                version: file.api_version,
                max_tokens: file.max_tokens,
                models: file.models,
                model: chosen,
                key,
                redactor,
            }),
        })
    }

    /// The model that will be used, as Anthropic names it.
    pub fn model_name(&self) -> &str {
        &self.inner.model.model
    }

    /// The most one answer may hold.
    pub fn max_tokens(&self) -> u32 {
        self.inner.max_tokens
    }

    /// What a call that used these tokens cost, rounded up, at this model's prices.
    pub fn cost_of(&self, tokens_in: u64, tokens_out: u64) -> Micros {
        pricing::text_tokens_of(&self.inner.model, tokens_in, tokens_out)
    }

    /// The models the data file has a price for.
    pub fn configured_models(&self) -> Vec<String> {
        self.inner.models.iter().map(|m| m.model.clone()).collect()
    }

    /// Sends a request body to `v1/messages` and returns the answer as JSON.
    pub async fn messages_json(
        &self,
        body: &Value,
        timeout: Duration,
    ) -> Result<Value, ProviderError> {
        let request = self
            .inner
            .request(self.inner.http.post(self.inner.url("v1/messages")?))
            .timeout(timeout)
            .json(body);
        self.inner.answer(request).await
    }

    /// Every model id the key can use. Free.
    pub async fn list_models(&self) -> Result<Vec<String>, ProviderError> {
        let mut listed = Vec::new();
        let mut after = String::new();
        for _ in 0..MAX_PAGES {
            let mut url = self.inner.url("v1/models")?;
            url.query_pairs_mut().append_pair("limit", "1000");
            if !after.is_empty() {
                url.query_pairs_mut().append_pair("after_id", &after);
            }
            let request = self
                .inner
                .request(self.inner.http.get(url))
                .timeout(Duration::from_secs(30));
            let page = self.inner.answer(request).await?;
            for model in page["data"].as_array().into_iter().flatten() {
                if let Some(id) = model["id"].as_str() {
                    listed.push(id.to_string());
                }
            }
            match (page["has_more"].as_bool(), page["last_id"].as_str()) {
                (Some(true), Some(last)) if !last.is_empty() => after = last.to_string(),
                _ => break,
            }
        }
        Ok(listed)
    }
}

impl Inner {
    fn url(&self, path: &str) -> Result<Url, ProviderError> {
        self.base
            .join(path)
            .map_err(|e| ProviderError::BadRequest(format!("bad address: {e}")))
    }

    fn request(&self, builder: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        builder
            .header("x-api-key", self.key.expose())
            .header("anthropic-version", &self.version)
    }

    async fn answer(&self, request: reqwest::RequestBuilder) -> Result<Value, ProviderError> {
        let response = request.send().await.map_err(|e| self.network_error(&e))?;
        let status = response.status().as_u16();
        let retry_after = response
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.trim().parse::<u64>().ok())
            .map(Duration::from_secs);
        if response
            .content_length()
            .is_some_and(|n| n as usize > MAX_ANSWER)
        {
            return Err(ProviderError::BadResponse(
                "the answer is far larger than any text".into(),
            ));
        }
        let bytes = response.bytes().await.map_err(|e| self.network_error(&e))?;
        if (300..400).contains(&status) {
            return Err(ProviderError::BadResponse(
                "the service redirected the request; redirects are never followed".into(),
            ));
        }
        let parsed: Result<Value, _> = serde_json::from_slice(&bytes);
        if !(200..300).contains(&status) {
            let message = match &parsed {
                Ok(value) if value["error"].is_object() => {
                    value["error"]["message"].as_str().unwrap_or("").to_string()
                }
                _ => String::from_utf8_lossy(&bytes[..bytes.len().min(200)]).to_string(),
            };
            return Err(self.map_error(status, &message, retry_after));
        }
        parsed.map_err(|_| {
            let start: String = String::from_utf8_lossy(&bytes[..bytes.len().min(40)])
                .chars()
                .filter(|c| !c.is_control())
                .collect();
            ProviderError::BadResponse(format!(
                "the service sent something other than JSON (it starts: {start})"
            ))
        })
    }

    fn network_error(&self, error: &reqwest::Error) -> ProviderError {
        let reason = if error.is_timeout() {
            "the request timed out".to_string()
        } else {
            self.redactor.redact(&error.to_string())
        };
        ProviderError::Network(reason)
    }

    /// The documented errors: 401 and 403 are the key or what it may do; 402 billing; 400, 404, 413
    /// are the request; 429 slow down; 409, 5xx and 529 are the service.
    fn map_error(
        &self,
        status: u16,
        message: &str,
        retry_after: Option<Duration>,
    ) -> ProviderError {
        let text = self.redactor.redact(message);
        match status {
            401 | 403 => ProviderError::Auth,
            402 => ProviderError::BadRequest(
                "the account has a billing problem or no credit; fix it in the Claude Console"
                    .into(),
            ),
            429 => ProviderError::RateLimited { retry_after },
            400 | 404 | 413 | 422 => ProviderError::BadRequest(text),
            408 | 499 => ProviderError::Network(text),
            409 | 500..=599 => ProviderError::ServerBusy(text),
            _ => ProviderError::BadResponse(format!("unexpected answer {status}: {text}")),
        }
    }
}
