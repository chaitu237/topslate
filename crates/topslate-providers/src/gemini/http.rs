//! Sending a request and understanding the answer.

use std::path::Path;
use std::time::Duration;

use base64::Engine as _;
use serde_json::Value;
use url::Url;

use super::Inner;
use crate::ProviderError;

/// The largest answer that is read: a minute of music is a few megabytes.
const MAX_ANSWER: u64 = 256 * 1024 * 1024;

/// Error codes that mean the provider's policy refused the content.
const BLOCKED: [&str; 12] = [
    "safety",
    "recitation",
    "language",
    "prohibited_content",
    "spii",
    "blocklist",
    "content_blocked",
    "image_safety",
    "image_prohibited_content",
    "image_recitation",
    "image_other",
    "no_image",
];

impl Inner {
    pub(super) fn redact(&self, text: &str) -> String {
        self.redactor.redact(text)
    }

    /// Sends one Interactions call and returns the finished interaction.
    /// `revision` adds the `Api-Revision` header, for the calls whose
    /// documentation shows it.
    pub(super) async fn interact(
        &self,
        body: &Value,
        revision: bool,
        timeout: Duration,
    ) -> Result<Value, ProviderError> {
        let value = self.interact_unchecked(body, revision, timeout).await?;
        match value.get("status").and_then(Value::as_str) {
            None | Some("completed") => Ok(value),
            Some(other) => Err(ProviderError::BadResponse(format!(
                "the request ended with status `{other}`"
            ))),
        }
    }

    /// As `interact`, without judging the interaction's status: for a caller that knows which
    /// statuses it can use (a function call may come back with a status other than `completed`).
    pub(super) async fn interact_unchecked(
        &self,
        body: &Value,
        revision: bool,
        timeout: Duration,
    ) -> Result<Value, ProviderError> {
        let url = self.endpoint("v1beta/interactions", &[])?;
        let mut request = self
            .http
            .post(url)
            .header("x-goog-api-key", self.key.expose())
            .timeout(timeout)
            .json(body);
        if revision {
            request = request.header("Api-Revision", "2026-05-20");
        }
        let value = self.answer(request).await?;
        if let Some(error) = value.get("error").filter(|e| e.is_object()) {
            return Err(self.error_from_object(200, error, None));
        }
        Ok(value)
    }

    pub(super) async fn get(
        &self,
        path: &str,
        query: &[(&str, &str)],
    ) -> Result<Value, ProviderError> {
        let url = self.endpoint(path, query)?;
        let request = self
            .http
            .get(url)
            .header("x-goog-api-key", self.key.expose())
            .timeout(Duration::from_secs(30));
        self.answer(request).await
    }

    fn endpoint(&self, path: &str, query: &[(&str, &str)]) -> Result<Url, ProviderError> {
        let mut url = self
            .base
            .join(path)
            .map_err(|e| ProviderError::BadRequest(format!("bad address: {e}")))?;
        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query);
        }
        Ok(url)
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
        if response.content_length().is_some_and(|n| n > MAX_ANSWER) {
            return Err(ProviderError::BadResponse(
                "the answer is far larger than any result".into(),
            ));
        }
        let bytes = response.bytes().await.map_err(|e| self.network_error(&e))?;
        if (300..400).contains(&status) {
            return Err(ProviderError::BadResponse(
                "the provider redirected the request; redirects are never followed".into(),
            ));
        }
        let parsed: Result<Value, _> = serde_json::from_slice(&bytes);
        if !(200..300).contains(&status) {
            return Err(match parsed {
                Ok(value) if value.get("error").is_some_and(Value::is_object) => {
                    self.error_from_object(status, &value["error"], retry_after)
                }
                _ => self.map_error(
                    status,
                    "",
                    &String::from_utf8_lossy(&bytes[..bytes.len().min(200)]),
                    retry_after,
                ),
            });
        }
        if bytes.is_empty() {
            return Err(ProviderError::BadResponse(
                "the provider sent an empty answer".into(),
            ));
        }
        parsed.map_err(|_| {
            let start: String = String::from_utf8_lossy(&bytes[..bytes.len().min(40)])
                .chars()
                .filter(|c| !c.is_control())
                .collect();
            ProviderError::BadResponse(format!(
                "the provider sent something other than JSON (it starts: {start})"
            ))
        })
    }

    fn network_error(&self, error: &reqwest::Error) -> ProviderError {
        let reason = if error.is_timeout() {
            "the request timed out".to_string()
        } else {
            self.redact(&error.to_string())
        };
        ProviderError::Network(reason)
    }

    fn error_from_object(
        &self,
        status: u16,
        error: &Value,
        retry_after: Option<Duration>,
    ) -> ProviderError {
        self.map_error(
            status,
            error["code"].as_str().unwrap_or(""),
            error["message"].as_str().unwrap_or(""),
            retry_after,
        )
    }

    /// The documented mapping from the provider's errors to ours.
    pub(super) fn map_error(
        &self,
        status: u16,
        code: &str,
        message: &str,
        retry_after: Option<Duration>,
    ) -> ProviderError {
        let text = self.redact(message);
        if BLOCKED.contains(&code) {
            return ProviderError::Rejected(text);
        }
        match (status, code) {
            (_, "quota_exceeded") => ProviderError::Rejected(format!(
                "the daily quota is used up; it resets at midnight Pacific time. {text}"
            )),
            (429, _) => ProviderError::RateLimited { retry_after },
            (401 | 403, _) => ProviderError::Auth,
            (402, _) => ProviderError::BadRequest(
                "the prepaid credit is used up; add credit to the Google account and try again"
                    .into(),
            ),
            (404, "model_not_found") => {
                ProviderError::BadRequest(format!("the model was not found: {text}"))
            }
            (404, _) => ProviderError::BadRequest(format!("not found: {text}")),
            (400 | 416, _) => ProviderError::BadRequest(text),
            (409, _) => ProviderError::ServerBusy(text),
            (408 | 499, _) => ProviderError::Network(text),
            (501, _) => ProviderError::Unsupported(text),
            (500..=599, _) => ProviderError::ServerBusy(text),
            _ => ProviderError::BadResponse(format!("unexpected answer {status}: {text}")),
        }
    }

    /// The content blocks the model produced, in order.
    pub(super) fn blocks(value: &Value) -> Vec<&Value> {
        value["steps"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|step| step["type"] == "model_output")
            .flat_map(|step| step["content"].as_array().into_iter().flatten())
            .collect()
    }

    /// The bytes of the last block of `kind`: inline data, or a link to this
    /// provider's own host. A link anywhere else is refused.
    pub(super) async fn media(
        &self,
        value: &Value,
        kind: &str,
        noun: &str,
    ) -> Result<Vec<u8>, ProviderError> {
        let block = Self::blocks(value)
            .into_iter()
            .rfind(|b| b["type"] == kind)
            .ok_or_else(|| ProviderError::BadResponse(format!("the answer contains no {noun}")))?;
        let bytes = match (
            block["data"].as_str().filter(|d| !d.is_empty()),
            block["uri"].as_str(),
        ) {
            (Some(data), _) => base64::engine::general_purpose::STANDARD
                .decode(data)
                .map_err(|_| {
                    ProviderError::BadResponse(format!("the {noun} is not valid base64"))
                })?,
            (None, Some(uri)) => self.fetch_link(uri, noun).await?,
            (None, None) => {
                return Err(ProviderError::BadResponse(format!(
                    "the {noun} came back empty"
                )));
            }
        };
        if bytes.is_empty() {
            return Err(ProviderError::BadResponse(format!(
                "the {noun} came back empty"
            )));
        }
        Ok(bytes)
    }

    async fn fetch_link(&self, uri: &str, noun: &str) -> Result<Vec<u8>, ProviderError> {
        let url = Url::parse(uri).map_err(|_| {
            ProviderError::BadResponse(format!("the {noun} link is not a valid address"))
        })?;
        let host = url.host_str().unwrap_or_default().to_string();
        if host != self.allowed_host {
            return Err(ProviderError::HostNotAllowed(host));
        }
        let response = self
            .http
            .get(url)
            .header("x-goog-api-key", self.key.expose())
            .timeout(Duration::from_secs(120))
            .send()
            .await
            .map_err(|e| self.network_error(&e))?;
        if !response.status().is_success() {
            return Err(self.map_error(
                response.status().as_u16(),
                "",
                "the result could not be downloaded",
                None,
            ));
        }
        if response.content_length().is_some_and(|n| n > MAX_ANSWER) {
            return Err(ProviderError::BadResponse(
                "the result is far larger than expected".into(),
            ));
        }
        Ok(response
            .bytes()
            .await
            .map_err(|e| self.network_error(&e))?
            .to_vec())
    }
}

/// Writes a result where the caller asked for it.
pub(super) async fn write(out: &Path, bytes: &[u8]) -> Result<(), ProviderError> {
    tokio::fs::write(out, bytes)
        .await
        .map_err(|e| ProviderError::BadResponse(format!("the result could not be saved: {e}")))
}
