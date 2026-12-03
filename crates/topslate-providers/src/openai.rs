//! Any service that speaks the OpenAI "chat completions" protocol, for text: the script and the
//! research. A server on this computer or a cloud service; where it is and what it costs come from
//! `data/providers/openai-compatible.toml`.
//!
//! The key, when there is one, is sent in a header, never in a URL, never logged, and never follows
//! a redirect. Calls go to the one host in the profile. This kind of service cannot search the web,
//! so research has no sources: its statements come out unsourced, which the rest of the program
//! shows as such.

use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use serde_json::{Value, json};
use topslate_core::Micros;
use topslate_data::{Profile, TextModel, check_base_url};
use topslate_secrets::{Redactor, Secret};
use url::Url;

use crate::gemini::{claims_from, summary_of};
use crate::{
    CallRecord, Estimate, ProviderError, Providers, Research, ResearchRequest, Researcher,
    TextGenerator, TextRequest, pricing, schema,
};

/// The largest answer that is read: text is a few kilobytes.
const MAX_ANSWER: usize = 16 * 1024 * 1024;

struct Inner {
    http: reqwest::Client,
    base: Url,
    profile: String,
    model: TextModel,
    key: Option<Secret>,
    redactor: Redactor,
}

#[derive(Clone)]
pub struct OpenAiCompatible {
    inner: Arc<Inner>,
}

impl OpenAiCompatible {
    /// `model` names one of the profile's models; the first is used when it is `None`. `base_url`
    /// replaces the profile's address (for tests, and for a local server on another port); it must
    /// pass the same rule the data file does.
    pub fn new(
        profile: Profile,
        model: Option<&str>,
        key: Option<Secret>,
        base_url: Option<Url>,
    ) -> Result<OpenAiCompatible, ProviderError> {
        let chosen = match model {
            None => profile.models.first(),
            Some(name) => profile.models.iter().find(|m| m.model == name),
        }
        .cloned()
        .ok_or_else(|| {
            ProviderError::BadRequest(format!(
                "`{}` is not a model of the profile `{}`; it has: {}",
                model.unwrap_or_default(),
                profile.name,
                profile
                    .models
                    .iter()
                    .map(|m| m.model.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ))
        })?;
        let base = match base_url {
            Some(url) => {
                // A key is only ever sent to the host the data file names, or to this computer.
                let own_host = Url::parse(&profile.base_url)
                    .ok()
                    .and_then(|u| u.host_str().map(str::to_string));
                let host = url.host_str().map(str::to_string);
                let here = matches!(
                    host.as_deref(),
                    Some("localhost" | "127.0.0.1" | "[::1]" | "::1")
                );
                if key.is_some() && !here && host != own_host {
                    return Err(ProviderError::BadRequest(format!(
                        "the address `{url}` is not the one in the data file for `{}`, and is not on this computer, so the key would not be sent there",
                        profile.name
                    )));
                }
                url
            }
            None => Url::parse(&profile.base_url).map_err(|e| {
                ProviderError::BadRequest(format!(
                    "the address of `{}` is not valid: {e}",
                    profile.name
                ))
            })?,
        };
        check_base_url(base.as_str()).map_err(ProviderError::BadRequest)?;
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("studio")
            .connect_timeout(Duration::from_secs(15))
            .build()
            .map_err(|e| ProviderError::Network(format!("the HTTP client could not start: {e}")))?;
        let mut redactor = Redactor::default();
        if let Some(key) = &key {
            redactor.register(key);
        }
        Ok(OpenAiCompatible {
            inner: Arc::new(Inner {
                http,
                base,
                profile: profile.name,
                model: chosen,
                key,
                redactor,
            }),
        })
    }

    /// The model that will be used, as the service names it.
    pub fn model_name(&self) -> &str {
        &self.inner.model.model
    }

    /// Sends a request body to `chat/completions` (the model name is the caller's to put in it) and
    /// returns the answer as JSON. For callers that speak more of the protocol than text, such as
    /// tool calling; the host, key and error rules are the same as for research and the script.
    pub async fn chat_json(&self, body: &Value, timeout: Duration) -> Result<Value, ProviderError> {
        self.inner.post_json(body, timeout).await
    }

    /// What a call that used these tokens cost, rounded up, at this model's prices.
    pub fn cost_of(&self, tokens_in: u64, tokens_out: u64) -> Micros {
        pricing::text_tokens_of(&self.inner.model, tokens_in, tokens_out)
    }

    /// The name the model has in the project's records: the profile, a slash, the model.
    pub fn record_name(&self) -> String {
        format!("{}/{}", self.inner.profile, self.inner.model.model)
    }

    pub fn text(&self) -> Arc<dyn TextGenerator> {
        Arc::new(Structured(self.inner.clone()))
    }

    pub fn researcher(&self) -> Arc<dyn Researcher> {
        Arc::new(Ungrounded(self.inner.clone()))
    }

    /// `base`, with this service doing the research and the script. Nothing else changes, not even
    /// the provider's name, so what the others already made is still reused.
    pub fn apply(self, base: Providers) -> Providers {
        let mut providers = base;
        let name = self.record_name();
        providers.models.text = name.clone();
        providers.models.research = name;
        providers.text = self.text();
        providers.researcher = self.researcher();
        providers
    }
}

struct Structured(Arc<Inner>);
struct Ungrounded(Arc<Inner>);

/// What a finished call returned: the words, and the tokens it says it used.
struct Answer {
    text: String,
    tokens: Option<(u64, u64)>,
}

impl Inner {
    fn record(&self, cost: Micros, started: Instant, prompt_version: &str) -> CallRecord {
        CallRecord {
            provider: format!("openai-compatible:{}", self.profile),
            model: self.model.model.clone(),
            cost,
            elapsed_ms: started.elapsed().as_millis() as u64,
            prompt_version: prompt_version.to_string(),
        }
    }

    fn redact(&self, text: &str) -> String {
        self.redactor.redact(text)
    }

    /// One chat call: the prompt as a single user message, and a schema when the answer must fit one.
    async fn chat(
        &self,
        prompt: &str,
        schema: Option<&Value>,
        timeout: Duration,
    ) -> Result<Answer, ProviderError> {
        let mut body = json!({
            "model": self.model.model,
            "messages": [{ "role": "user", "content": prompt }],
            "stream": false,
        });
        if let Some(schema) = schema {
            body["response_format"] = json!({
                "type": "json_schema",
                "json_schema": { "name": "answer", "schema": schema },
            });
        }
        let value = self.post_json(&body, timeout).await?;
        self.read(&value)
    }

    /// Sends a request body to `chat/completions` and returns the answer as JSON. Everything that
    /// keeps the key safe happens here: the one host, no redirects, the key in a header only, a size
    /// limit, errors mapped to ours with the key removed from their words.
    async fn post_json(&self, body: &Value, timeout: Duration) -> Result<Value, ProviderError> {
        let url = self
            .base
            .join("chat/completions")
            .map_err(|e| ProviderError::BadRequest(format!("bad address: {e}")))?;
        let mut request = self.http.post(url).timeout(timeout).json(body);
        if let Some(key) = &self.key {
            request = request.bearer_auth(key.expose());
        }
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
            let (code, message) = match &parsed {
                Ok(value) if value["error"].is_object() => (
                    value["error"]["code"].as_str().unwrap_or("").to_string(),
                    value["error"]["message"].as_str().unwrap_or("").to_string(),
                ),
                _ => (
                    String::new(),
                    String::from_utf8_lossy(&bytes[..bytes.len().min(200)]).to_string(),
                ),
            };
            return Err(self.map_error(status, &code, &message, retry_after));
        }
        let value = parsed.map_err(|_| {
            let start: String = String::from_utf8_lossy(&bytes[..bytes.len().min(40)])
                .chars()
                .filter(|c| !c.is_control())
                .collect();
            ProviderError::BadResponse(format!(
                "the service sent something other than JSON (it starts: {start})"
            ))
        })?;
        Ok(value)
    }

    fn read(&self, value: &Value) -> Result<Answer, ProviderError> {
        let choice = value["choices"]
            .as_array()
            .and_then(|c| c.first())
            .ok_or_else(|| ProviderError::BadResponse("the service gave no answer".into()))?;
        if let Some(refusal) = choice["message"]["refusal"]
            .as_str()
            .filter(|r| !r.is_empty())
        {
            return Err(ProviderError::Rejected(self.redact(refusal)));
        }
        match choice["finish_reason"].as_str() {
            Some("length") => {
                return Err(ProviderError::BadResponse(
                    "the answer was cut off because it reached the model's length limit".into(),
                ));
            }
            Some("content_filter") => {
                return Err(ProviderError::Rejected(
                    "the service's content filter stopped the answer".into(),
                ));
            }
            _ => {}
        }
        let text = choice["message"]["content"]
            .as_str()
            .ok_or_else(|| ProviderError::BadResponse("the answer contains no text".into()))?
            .to_string();
        let n = |key: &str| value["usage"][key].as_u64();
        let tokens = match (n("prompt_tokens"), n("completion_tokens")) {
            (Some(i), Some(o)) if i + o > 0 => Some((i, o)),
            _ => None,
        };
        Ok(Answer { text, tokens })
    }

    fn network_error(&self, error: &reqwest::Error) -> ProviderError {
        let reason = if error.is_timeout() {
            "the request timed out".to_string()
        } else {
            format!(
                "{} (is the server at {} running?)",
                self.redact(&error.to_string()),
                self.base.host_str().unwrap_or_default()
            )
        };
        ProviderError::Network(reason)
    }

    fn map_error(
        &self,
        status: u16,
        code: &str,
        message: &str,
        retry_after: Option<Duration>,
    ) -> ProviderError {
        let text = self.redact(message);
        match (status, code) {
            (_, "insufficient_quota") => ProviderError::Rejected(format!(
                "the quota or credit is used up; add credit or wait for it to reset. {text}"
            )),
            (429, _) => ProviderError::RateLimited { retry_after },
            (401 | 403, _) => ProviderError::Auth,
            (402, _) => ProviderError::BadRequest(
                "the prepaid credit is used up; add credit and try again".into(),
            ),
            (404, _) => ProviderError::BadRequest(format!(
                "the model was not found (a local server may need it pulled first): {text}"
            )),
            (400 | 413 | 422, _) => ProviderError::BadRequest(text),
            (408 | 499, _) => ProviderError::Network(text),
            (501, _) => ProviderError::Unsupported(text),
            (500..=599, _) => ProviderError::ServerBusy(text),
            _ => ProviderError::BadResponse(format!("unexpected answer {status}: {text}")),
        }
    }
}

#[async_trait]
impl TextGenerator for Structured {
    fn estimate(&self, request: &TextRequest) -> Estimate {
        Estimate {
            cost: pricing::text_of(
                &self.0.model,
                request.prompt.len(),
                self.0.model.script_output_tokens,
            ),
            seconds: self.0.model.seconds,
        }
    }

    async fn run(&self, request: &TextRequest) -> Result<(Value, CallRecord), ProviderError> {
        let started = Instant::now();
        let answer = self
            .0
            .chat(
                &request.prompt,
                Some(&request.schema),
                Duration::from_secs(600),
            )
            .await?;
        // Strict on purpose: an answer that is not exactly the JSON asked for is not repaired.
        let value: Value = serde_json::from_str(answer.text.trim()).map_err(|_| {
            ProviderError::BadResponse("the answer is not the JSON that was asked for".into())
        })?;
        schema::check(&value, &request.schema).map_err(|why| {
            ProviderError::BadResponse(format!("the answer does not fit the schema: {why}"))
        })?;
        let cost = match answer.tokens {
            Some((i, o)) => pricing::text_tokens_of(&self.0.model, i, o),
            None => self.estimate(request).cost,
        };
        Ok((value, self.0.record(cost, started, &request.prompt_version)))
    }
}

#[async_trait]
impl Researcher for Ungrounded {
    fn estimate(&self, request: &ResearchRequest) -> Estimate {
        Estimate {
            cost: pricing::text_of(
                &self.0.model,
                request.prompt.len(),
                self.0.model.research_output_tokens,
            ),
            seconds: self.0.model.seconds,
        }
    }

    async fn run(
        &self,
        request: &ResearchRequest,
    ) -> Result<(Research, CallRecord), ProviderError> {
        let started = Instant::now();
        let answer = self
            .0
            .chat(&request.prompt, None, Duration::from_secs(600))
            .await?;
        let claims = claims_from(&answer.text, &[]);
        if claims.is_empty() {
            return Err(ProviderError::BadResponse(
                "the research answer contains no statements".into(),
            ));
        }
        let summary = summary_of(&claims);
        let cost = match answer.tokens {
            Some((i, o)) => pricing::text_tokens_of(&self.0.model, i, o),
            None => self.estimate(request).cost,
        };
        Ok((
            Research { summary, claims },
            self.0.record(cost, started, &request.prompt_version),
        ))
    }
}
