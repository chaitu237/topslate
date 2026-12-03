//! The recipe adapter (F5 of `docs/plan/PROVIDER-FRAMEWORK.md`): a provider described by a recipe
//! file is started, checked and collected through the same steps as every slow maker. It holds no
//! provider-specific code. Every request is checked before it is sent: https only, and only to the
//! recipe's own hosts; every reply and file is limited in size and time; the key goes only in its
//! header and is taken out of anything said or written.

use std::path::Path;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use serde_json::Value;
use topslate_data::catalog::{Capability, ModelEntry, PriceRule, Usage};
use topslate_data::recipe::Recipe;
use topslate_secrets::{Redactor, Secret};
use url::Url;

use crate::{CallRecord, Estimate, MediaMaker, MediaRequest, Poll, ProviderError};

pub struct RecipeMaker {
    recipe: Recipe,
    key: Secret,
    entry: ModelEntry,
    http: reqwest::Client,
    base: Url,
    /// A fake server on this computer stands in for the recipe's own host (tests only).
    fake: Option<String>,
    redactor: Redactor,
}

/// `host` or `host:port`, as a request's address names it.
fn host_port(url: &Url) -> String {
    match (url.host_str(), url.port()) {
        (Some(h), Some(p)) => format!("{h}:{p}"),
        (Some(h), None) => h.to_string(),
        _ => String::new(),
    }
}

/// A provider's job id goes into an address, so only plain characters are taken.
fn job_id_ok(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 200
        && id != "."
        && id != ".."
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | ':' | '-'))
}

impl RecipeMaker {
    /// A maker for `recipe`, priced by its catalog `entry`. A model with no price cannot be used.
    pub fn new(
        recipe: Recipe,
        key: Secret,
        entry: ModelEntry,
    ) -> Result<RecipeMaker, ProviderError> {
        let base = Url::parse(&recipe.base_url).map_err(|e| {
            ProviderError::BadRequest(format!("the recipe's address is not valid: {e}"))
        })?;
        RecipeMaker::build(recipe, key, entry, base, None)
    }

    /// For tests only: the recipe's own host is replaced by a fake server, which must be on this
    /// computer (it is the only http a recipe ever reaches). Every other rule is unchanged.
    pub fn against_fake_server(
        recipe: Recipe,
        key: Secret,
        entry: ModelEntry,
        server: &str,
    ) -> Result<RecipeMaker, ProviderError> {
        let base = Url::parse(&format!("{}/", server.trim_end_matches('/'))).map_err(|e| {
            ProviderError::BadRequest(format!("the fake server's address is not valid: {e}"))
        })?;
        let local = matches!(base.host_str(), Some("127.0.0.1" | "localhost"));
        if base.scheme() != "http" || !local {
            return Err(ProviderError::BadRequest(
                "a fake server must be http on this computer".into(),
            ));
        }
        let fake = host_port(&base);
        RecipeMaker::build(recipe, key, entry, base, Some(fake))
    }

    fn build(
        recipe: Recipe,
        key: Secret,
        entry: ModelEntry,
        base: Url,
        fake: Option<String>,
    ) -> Result<RecipeMaker, ProviderError> {
        if entry.price == PriceRule::NotPriced {
            return Err(ProviderError::Unsupported(format!(
                "`{}` is not priced, so it cannot be used",
                entry.id
            )));
        }
        let http = reqwest::Client::builder()
            // A redirect could lead anywhere; none is followed.
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("studio")
            .connect_timeout(Duration::from_secs(15))
            .build()
            .map_err(|e| ProviderError::Network(format!("the HTTP client could not start: {e}")))?;
        let mut redactor = Redactor::default();
        redactor.register(&key);
        Ok(RecipeMaker {
            recipe,
            key,
            entry,
            http,
            base,
            fake,
            redactor,
        })
    }

    fn redact(&self, text: &str) -> String {
        self.redactor.redact(text)
    }

    /// Whether a request may go to `url`: https to the recipe's hosts (or http to the fake server).
    fn check(&self, url: &Url) -> Result<(), ProviderError> {
        let here = host_port(url);
        if let Some(fake) = &self.fake
            && &here == fake
        {
            return Ok(());
        }
        let host = url.host_str().unwrap_or_default();
        let ours = if self.fake.is_some() {
            // With a fake server, the recipe's own host is the server; its listed hosts stay listed.
            self.recipe.result_hosts.iter().any(|h| h == host)
        } else {
            self.recipe.may_reach(host)
        };
        if !ours {
            return Err(ProviderError::HostNotAllowed(host.to_string()));
        }
        if url.scheme() != "https" || url.port().is_some_and(|p| p != 443) {
            return Err(ProviderError::BadRequest(format!(
                "`{}` is not https on the usual port; a recipe reaches only https",
                url.as_str()
            )));
        }
        Ok(())
    }

    fn address(&self, path: &str) -> Result<Url, ProviderError> {
        let url = self
            .base
            .join(path)
            .map_err(|e| ProviderError::BadRequest(format!("bad address: {e}")))?;
        self.check(&url)?;
        Ok(url)
    }

    fn authorised(&self, request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        let auth = &self.recipe.auth;
        let value = match &auth.scheme {
            Some(scheme) => format!("{scheme} {}", self.key.expose()),
            None => self.key.expose().to_string(),
        };
        request.header(auth.header.as_str(), value)
    }

    fn network(&self, e: &reqwest::Error) -> ProviderError {
        if e.is_timeout() {
            ProviderError::ServerBusy(format!(
                "no answer within {} seconds",
                self.recipe.limits.request_seconds
            ))
        } else {
            ProviderError::Network(self.redact(&e.to_string()))
        }
    }

    /// Sends a request and reads the reply as JSON, within the recipe's size and time limits.
    async fn json(&self, request: reqwest::RequestBuilder) -> Result<Value, ProviderError> {
        let limit = self.recipe.limits.reply_bytes;
        let mut response = self
            .authorised(request)
            .timeout(Duration::from_secs(u64::from(
                self.recipe.limits.request_seconds,
            )))
            .send()
            .await
            .map_err(|e| self.network(&e))?;
        let status = response.status().as_u16();
        if response.content_length().is_some_and(|n| n > limit) {
            return Err(ProviderError::BadResponse(format!(
                "the reply is larger than the recipe allows ({limit} bytes)"
            )));
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|e| self.network(&e))? {
            bytes.extend_from_slice(&chunk);
            if bytes.len() as u64 > limit {
                return Err(ProviderError::BadResponse(format!(
                    "the reply is larger than the recipe allows ({limit} bytes)"
                )));
            }
        }
        if !(200..300).contains(&status) {
            let said: String = String::from_utf8_lossy(&bytes).chars().take(300).collect();
            let said = self.redact(said.trim());
            return Err(match status {
                401 | 403 => ProviderError::Auth,
                429 => ProviderError::RateLimited { retry_after: None },
                500..=599 => ProviderError::ServerBusy(format!("{status}: {said}")),
                _ => ProviderError::Rejected(format!("{status}: {said}")),
            });
        }
        serde_json::from_slice(&bytes).map_err(|e| {
            ProviderError::BadResponse(self.redact(&format!("the reply is not JSON: {e}")))
        })
    }

    /// The start template filled in: JSON strings escaped, nothing else understood.
    fn fill(&self, text: &str, request: &MediaRequest, in_json: bool) -> String {
        let escape = |s: &str| {
            if in_json {
                let quoted = serde_json::to_string(s).unwrap_or_default();
                quoted[1..quoted.len() - 1].to_string()
            } else {
                url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
            }
        };
        let aspect = match request.aspect {
            topslate_core::Aspect::Landscape => "16:9",
            topslate_core::Aspect::Vertical => "9:16",
        };
        let duration = request
            .choices
            .get("duration_seconds")
            .cloned()
            .unwrap_or_else(|| "5".to_string());
        // A number's place takes digits only, so a value can never close a string or add a field.
        let duration: String = duration.chars().filter(char::is_ascii_digit).collect();
        text.replace("{{prompt}}", &escape(&request.prompt))
            .replace("{{aspect}}", &escape(aspect))
            .replace("{{duration_seconds}}", &duration)
    }

    fn found<'v>(
        &self,
        value: &'v Value,
        path: &topslate_data::recipe::JsonPath,
    ) -> Result<&'v Value, ProviderError> {
        path.find(value)
            .ok_or_else(|| ProviderError::BadResponse(format!("the reply has nothing at {path}")))
    }

    /// The job's state, asked at the provider.
    async fn ask(&self, remote: &str) -> Result<Value, ProviderError> {
        if !job_id_ok(remote) {
            return Err(ProviderError::BadRequest(
                "that job id has characters that cannot go in an address".into(),
            ));
        }
        let url = self.address(&self.recipe.poll.path.replace("{{job_id}}", remote))?;
        self.json(self.http.get(url)).await
    }
}

#[async_trait]
impl MediaMaker for RecipeMaker {
    fn provider(&self) -> &str {
        &self.recipe.id
    }

    fn model(&self, _capability: Capability) -> String {
        self.recipe.model.clone()
    }

    fn estimate(&self, request: &MediaRequest) -> Estimate {
        let seconds = request
            .choices
            .get("duration_seconds")
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(5);
        let usage = Usage {
            choices: request.choices.clone(),
            seconds_ms: Some(seconds * 1_000),
            ..Usage::default()
        };
        Estimate {
            // `new` refuses a model with no price; one whose rule cannot read this request is
            // estimated at the most it could be, so it is never shown as cheap.
            cost: self
                .entry
                .estimate(&usage)
                .unwrap_or(topslate_core::Micros(i64::MAX / 4)),
            seconds: self.recipe.poll.give_up_after_seconds,
        }
    }

    fn poll_every(&self) -> Duration {
        Duration::from_secs(u64::from(self.recipe.poll.every_seconds))
    }

    fn give_up_after(&self) -> Duration {
        Duration::from_secs(u64::from(self.recipe.poll.give_up_after_seconds))
    }

    async fn submit(&self, request: &MediaRequest) -> Result<String, ProviderError> {
        let start = &self.recipe.start;
        let url = self.address(&self.fill(&start.path, request, false))?;
        let mut call = if start.method == "GET" {
            self.http.get(url)
        } else {
            self.http.post(url)
        };
        if let Some(body) = &start.body {
            call = call
                .header("content-type", "application/json")
                .body(self.fill(body, request, true));
        }
        let reply = self.json(call).await?;
        let id = match self.found(&reply, &start.job_id)? {
            Value::String(s) => s.clone(),
            Value::Number(n) => n.to_string(),
            _ => {
                return Err(ProviderError::BadResponse(format!(
                    "the job id at {} is not text",
                    start.job_id
                )));
            }
        };
        if !job_id_ok(&id) {
            return Err(ProviderError::BadResponse(
                "the provider's job id has characters that cannot go in an address".into(),
            ));
        }
        Ok(id)
    }

    async fn poll(&self, remote: &str) -> Result<Poll, ProviderError> {
        let reply = self.ask(remote).await?;
        let check = &self.recipe.poll;
        let state = self
            .found(&reply, &check.state)?
            .as_str()
            .unwrap_or_default()
            .to_string();
        Ok(if check.ready.contains(&state) {
            Poll::Ready
        } else if check.failed.contains(&state) {
            let why = check
                .error
                .as_ref()
                .and_then(|p| p.find(&reply))
                .and_then(Value::as_str)
                .map_or_else(|| format!("the provider says `{state}`"), str::to_string);
            Poll::Failed(self.redact(&why))
        } else {
            Poll::Waiting
        })
    }

    async fn fetch(&self, remote: &str, to: &Path) -> Result<CallRecord, ProviderError> {
        let began = Instant::now();
        let reply = self.ask(remote).await?;
        let state = self
            .found(&reply, &self.recipe.poll.state)?
            .as_str()
            .unwrap_or_default();
        if !self.recipe.poll.ready.iter().any(|r| r == state) {
            return Err(ProviderError::BadRequest(format!(
                "the job is `{state}`, not ready"
            )));
        }
        let link = self
            .found(&reply, &self.recipe.result_url)?
            .as_str()
            .ok_or_else(|| ProviderError::BadResponse("the result's address is not text".into()))?;
        let url = Url::parse(link)
            .map_err(|_| ProviderError::BadResponse("the result's address is not valid".into()))?;
        self.check(&url)?;
        let limit = self.recipe.limits.file_bytes;
        let mut response = self
            .authorised(self.http.get(url))
            .timeout(Duration::from_secs(
                u64::from(self.recipe.limits.request_seconds) * 10,
            ))
            .send()
            .await
            .map_err(|e| self.network(&e))?;
        if !response.status().is_success() {
            return Err(ProviderError::Rejected(format!(
                "the result could not be fetched: {}",
                response.status().as_u16()
            )));
        }
        if response.content_length().is_some_and(|n| n > limit) {
            return Err(ProviderError::BadResponse(format!(
                "the result is larger than the recipe allows ({limit} bytes)"
            )));
        }
        // Written beside the target and moved into place only when whole.
        let partial = to.with_extension("partial");
        let outcome = async {
            let mut bytes: u64 = 0;
            let mut file = tokio::fs::File::create(&partial).await.map_err(|e| {
                ProviderError::BadResponse(format!("the result could not be saved: {e}"))
            })?;
            use tokio::io::AsyncWriteExt;
            while let Some(chunk) = response.chunk().await.map_err(|e| self.network(&e))? {
                bytes += chunk.len() as u64;
                if bytes > limit {
                    return Err(ProviderError::BadResponse(format!(
                        "the result is larger than the recipe allows ({limit} bytes)"
                    )));
                }
                file.write_all(&chunk).await.map_err(|e| {
                    ProviderError::BadResponse(format!("the result could not be saved: {e}"))
                })?;
            }
            file.flush().await.map_err(|e| {
                ProviderError::BadResponse(format!("the result could not be saved: {e}"))
            })?;
            tokio::fs::rename(&partial, to).await.map_err(|e| {
                ProviderError::BadResponse(format!("the result could not be saved: {e}"))
            })
        }
        .await;
        if outcome.is_err() {
            let _ = tokio::fs::remove_file(&partial).await;
        }
        outcome?;
        Ok(CallRecord {
            provider: self.recipe.id.clone(),
            model: self.recipe.model.clone(),
            // A recipe provider reports no cost; the job runner counts the job at its estimate.
            cost: topslate_core::Micros::ZERO,
            elapsed_ms: began.elapsed().as_millis() as u64,
            prompt_version: "direct.v1".into(),
        })
    }
}
