use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use base64::Engine as _;
use serde_json::json;
use topslate_core::{FLICKS_PER_SECOND, Flicks, WordCue};

use super::Inner;
use crate::{CallRecord, Estimate, ProviderError, TranscribeRequest, Transcriber, pricing};

pub(super) struct Transcribe(pub Arc<Inner>);

/// Inline audio is limited to 100 MB a request; stay well under it.
const MAX_INLINE: usize = 90 * 1024 * 1024;

fn mime_of(head: &[u8]) -> Option<&'static str> {
    if head.len() >= 12 && head.starts_with(b"RIFF") && &head[8..12] == b"WAVE" {
        Some("audio/wav")
    } else if head.starts_with(b"ID3")
        || (head.len() > 1 && head[0] == 0xFF && head[1] & 0xE0 == 0xE0)
    {
        Some("audio/mp3")
    } else if head.starts_with(b"fLaC") {
        Some("audio/flac")
    } else if head.starts_with(b"OggS") {
        Some("audio/ogg")
    } else if head.len() >= 8 && &head[4..8] == b"ftyp" {
        Some("audio/m4a")
    } else {
        None
    }
}

/// `"0.100s"` as exact time.
pub(super) fn offset(text: &str) -> Option<Flicks> {
    let digits = text.trim().strip_suffix('s')?;
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    let numeric = |t: &str| t.bytes().all(|b| b.is_ascii_digit());
    if whole.is_empty() || !numeric(whole) || !numeric(fraction) || fraction.len() > 9 {
        return None;
    }
    let whole: i128 = whole.parse().ok()?;
    let fraction_value: i128 = if fraction.is_empty() {
        0
    } else {
        fraction.parse().ok()?
    };
    let scale = 10_i128.pow(fraction.len() as u32);
    let flicks = whole * i128::from(FLICKS_PER_SECOND)
        + fraction_value * i128::from(FLICKS_PER_SECOND) / scale;
    i64::try_from(flicks).ok().map(Flicks)
}

#[async_trait]
impl Transcriber for Transcribe {
    fn estimate(&self, request: &TranscribeRequest) -> Estimate {
        self.0.estimate(
            pricing::transcribe(&self.0.file, request.length),
            self.0.file.transcribe.seconds,
        )
    }

    async fn run(
        &self,
        request: &TranscribeRequest,
    ) -> Result<(Vec<WordCue>, CallRecord), ProviderError> {
        let started = Instant::now();
        let file = &self.0.file;
        let limit = i64::from(file.transcribe.max_timed_minutes);
        if request.length.to_millis() > limit * 60_000 {
            return Err(ProviderError::Unsupported(format!(
                "word timings are limited to {limit} minutes of audio and this recording is longer"
            )));
        }
        let bytes = tokio::fs::read(&request.audio).await.map_err(|e| {
            ProviderError::BadRequest(format!("the recording could not be read: {e}"))
        })?;
        let mime = mime_of(&bytes[..bytes.len().min(16)]).ok_or_else(|| {
            ProviderError::Unsupported(
                "the recording is not in a format the transcriber accepts".into(),
            )
        })?;
        if bytes.len() > MAX_INLINE {
            return Err(ProviderError::Unsupported(
                "the recording is too large to send in one request".into(),
            ));
        }
        let mut config =
            json!({ "mode": { "type": "verbatim", "timestamp_granularities": ["word"] } });
        if let Some(language) = &request.language {
            config["language_codes"] = json!([language]);
        }
        let body = json!({
            "model": file.transcribe.model,
            "input": [{
                "type": "audio",
                "mime_type": mime,
                "data": base64::engine::general_purpose::STANDARD.encode(&bytes),
            }],
            "generation_config": { "transcription_config": config },
            "store": false,
        });
        let answer = self
            .0
            .interact(&body, false, Duration::from_secs(300))
            .await?;

        let mut cues = Vec::new();
        for block in Inner::blocks(&answer) {
            for note in block["annotations"].as_array().into_iter().flatten() {
                if note["type"] != "word_info" {
                    continue;
                }
                let (Some(word), Some(start), Some(end)) = (
                    note["text"].as_str(),
                    note["start_offset"].as_str().and_then(offset),
                    note["end_offset"].as_str().and_then(offset),
                ) else {
                    return Err(ProviderError::BadResponse(
                        "a word came back without usable timing".into(),
                    ));
                };
                cues.push(WordCue {
                    word: word.to_string(),
                    start,
                    end: end.max(start),
                });
            }
        }
        if cues.is_empty() {
            return Err(ProviderError::BadResponse(
                "no word timings came back".into(),
            ));
        }
        let cost = pricing::transcribe(file, request.length);
        Ok((
            cues,
            self.0
                .record(&file.transcribe.model, cost, started, "transcribe.v1"),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offsets_are_read_exactly() {
        assert_eq!(offset("0.100s"), Some(Flicks::from_millis(100)));
        assert_eq!(offset("12s"), Some(Flicks::from_millis(12_000)));
        assert_eq!(offset("1.5s"), Some(Flicks::from_millis(1_500)));
        assert_eq!(offset("0.123456789s"), Some(Flicks(87_111_110)));
        assert_eq!(offset("0.100"), None);
        assert_eq!(offset("-1s"), None);
        assert_eq!(offset(".5s"), None);
        assert_eq!(offset("abc"), None);
    }

    #[test]
    fn recordings_are_recognised_by_their_first_bytes() {
        assert_eq!(mime_of(b"RIFF\0\0\0\0WAVEfmt "), Some("audio/wav"));
        assert_eq!(mime_of(b"ID3\x04"), Some("audio/mp3"));
        assert_eq!(mime_of(b"<html>"), None);
    }
}
