//! Asking a text model for the best moments of a talk (D7).

use serde_json::{Value, json};
use topslate_core::highlights::{Moment, Spoken, check_answer};
use topslate_core::transcript::heard_words;
use topslate_core::{Flicks, Micros};
use topslate_jobs::{Done, JobKind, JobSpec};
use topslate_providers::{ProviderError, TextRequest, schema};

use crate::{Engine, PipelineError};

/// What `topslate highlights` did.
#[derive(Clone, Debug)]
pub struct HighlightReport {
    pub moments: Vec<Moment>,
    pub spent: Micros,
}

impl Engine {
    /// What asking for the moments would cost. Nothing, once the answer is kept.
    pub fn highlight_estimate(
        &self,
        count: usize,
        min: Flicks,
        max: Flicks,
    ) -> Result<Micros, PipelineError> {
        let words = self.spoken_words()?;
        let (spec, _) = self.highlight_plan(&words, count, min, max);
        if self.finished(&spec)?.is_some() {
            Ok(Micros::ZERO)
        } else {
            Ok(spec.estimate.cost)
        }
    }

    /// Asks for the moments, checks the answer, and keeps it. A bad answer fails
    /// the job, so it is never reused.
    pub async fn highlights(
        &self,
        count: usize,
        min: Flicks,
        max: Flicks,
    ) -> Result<HighlightReport, PipelineError> {
        let words = self.spoken_words()?;
        let (spec, request) = self.highlight_plan(&words, count, min, max);
        let outcome = self
            .runner
            .run(spec, || {
                self.fetch_highlights(&request, &words, count, min, max)
            })
            .await?;
        let text = serde_json::to_string(&outcome.result).unwrap_or_default();
        let moments = check_answer(&text, &words, count, min, max).map_err(|why| {
            PipelineError::Job(format!("the highlights could not be used: {why}"))
        })?;
        let mut report = HighlightReport {
            moments,
            spent: Micros::ZERO,
        };
        if outcome.reused {
            // already zero
        } else {
            report.spent = outcome.cost;
        }
        Ok(report)
    }

    fn spoken_words(&self) -> Result<Vec<Spoken>, PipelineError> {
        let store = self.lock();
        let project = store.project().clone();
        let heard = heard_words(&project, &|asset| {
            store.transcript(asset).ok().flatten().map(|(cues, _)| cues)
        });
        if heard.is_empty() {
            return Err(PipelineError::Job(
                "no words have been heard in this project's footage yet".to_string(),
            ));
        }
        Ok(heard
            .into_iter()
            .map(|word| Spoken {
                text: word.word,
                start: word.source_start,
                end: word.source_end,
            })
            .collect())
    }

    fn highlight_plan(
        &self,
        words: &[Spoken],
        count: usize,
        min: Flicks,
        max: Flicks,
    ) -> (JobSpec, TextRequest) {
        let transcript = words
            .iter()
            .enumerate()
            .map(|(index, word)| {
                format!(
                    "{} {:.1} {}",
                    index + 1,
                    word.start.to_millis() as f64 / 1_000.0,
                    word.text
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        let shape = r#"{"highlights":[{"first":1,"last":40,"title":"A title","reason":"One sentence.","hook":"A line."}]}"#;
        let prompt = self.data.prompts.highlights.fill(&[
            ("count", &count.to_string()),
            (
                "min_seconds",
                &format!("{}", min.to_millis() as f64 / 1_000.0),
            ),
            (
                "max_seconds",
                &format!("{}", max.to_millis() as f64 / 1_000.0),
            ),
            ("shape", shape),
            ("transcript", &transcript),
        ]);
        let request = TextRequest {
            prompt,
            schema: highlight_schema(count),
            prompt_version: self.data.prompts.highlights.version.clone(),
        };
        let spec = JobSpec {
            kind: JobKind::Highlights,
            provider: self.providers.name.clone(),
            model: self.providers.models.text.clone(),
            prompt_version: request.prompt_version.clone(),
            request: json!({
                "count": count,
                "min_ms": min.0,
                "max_ms": max.0,
                "words": words.len(),
                "prompt": request.prompt,
            }),
            estimate: self.providers.text.estimate(&request),
        };
        (spec, request)
    }

    async fn fetch_highlights(
        &self,
        request: &TextRequest,
        words: &[Spoken],
        count: usize,
        min: Flicks,
        max: Flicks,
    ) -> Result<Done, ProviderError> {
        let (value, record) = self.providers.text.run(request).await?;
        schema::check(&value, &request.schema).map_err(|why| {
            ProviderError::BadResponse(format!(
                "the highlights do not fit what was asked for: {why}"
            ))
        })?;
        let text = serde_json::to_string(&value).unwrap_or_default();
        check_answer(&text, words, count, min, max).map_err(ProviderError::BadResponse)?;
        Ok(Done {
            result: value,
            record: Some(record),
        })
    }
}

fn highlight_schema(count: usize) -> Value {
    json!({
        "type": "object",
        "required": ["highlights"],
        "properties": {
            "highlights": {
                "type": "array",
                "minItems": count,
                "maxItems": count,
                "items": {
                    "type": "object",
                    "required": ["first", "last", "title", "reason", "hook"],
                    "properties": {
                        "first": { "type": "integer", "minimum": 1 },
                        "last": { "type": "integer", "minimum": 1 },
                        "title": { "type": "string", "minLength": 1, "maxLength": 80 },
                        "reason": { "type": "string", "minLength": 1, "maxLength": 240 },
                        "hook": { "type": "string", "minLength": 1, "maxLength": 120 }
                    }
                }
            }
        }
    })
}
