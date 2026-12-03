//! Structured text and grounded research.

use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use serde_json::{Value, json};
use topslate_core::Micros;

use super::Inner;
use crate::{
    CallRecord, Claim, Estimate, ProviderError, Research, ResearchRequest, Researcher, Source,
    TextGenerator, TextRequest, pricing, schema,
};

pub(super) struct Structured(pub Arc<Inner>);
pub(super) struct Grounded(pub Arc<Inner>);

/// What the model said, from the last text block of its output.
fn last_text(answer: &Value) -> Option<&Value> {
    Inner::blocks(answer)
        .into_iter()
        .rfind(|b| b["type"] == "text")
}

/// Tokens the call used, if the answer says. Search results fed to the
/// model are billed as input; thinking is billed as output.
fn usage(answer: &Value) -> Option<(u64, u64)> {
    let usage = answer.get("usage")?;
    let n = |key: &str| usage[key].as_u64().unwrap_or(0);
    let tokens_in = n("total_input_tokens") + n("total_tool_use_tokens");
    let tokens_out = n("total_output_tokens") + n("total_thought_tokens");
    (tokens_in + tokens_out > 0).then_some((tokens_in, tokens_out))
}

#[async_trait]
impl TextGenerator for Structured {
    fn estimate(&self, request: &TextRequest) -> Estimate {
        self.0.estimate(
            pricing::text(
                &self.0.file,
                request.prompt.len(),
                self.0.file.text.script_output_tokens,
            ),
            self.0.file.text.seconds,
        )
    }

    async fn run(&self, request: &TextRequest) -> Result<(Value, CallRecord), ProviderError> {
        let started = Instant::now();
        let model = &self.0.file.text.model;
        let body = json!({
            "model": model,
            "input": request.prompt,
            "response_format": { "type": "text", "mime_type": "application/json", "schema": request.schema },
            "store": false,
        });
        let answer = self
            .0
            .interact(&body, true, Duration::from_secs(240))
            .await?;
        let text = last_text(&answer)
            .and_then(|b| b["text"].as_str())
            .ok_or_else(|| ProviderError::BadResponse("the answer contains no text".into()))?;
        // Strict on purpose: an answer that is not exactly the JSON asked for is not repaired.
        let value: Value = serde_json::from_str(text.trim()).map_err(|_| {
            ProviderError::BadResponse("the answer is not the JSON that was asked for".into())
        })?;
        schema::check(&value, &request.schema).map_err(|why| {
            ProviderError::BadResponse(format!("the answer does not fit the schema: {why}"))
        })?;
        let cost = match usage(&answer) {
            Some((i, o)) => pricing::text_tokens(&self.0.file, i, o),
            None => pricing::text(
                &self.0.file,
                request.prompt.len(),
                self.0.file.text.script_output_tokens,
            ),
        };
        Ok((
            value,
            self.0.record(model, cost, started, &request.prompt_version),
        ))
    }
}

#[async_trait]
impl Researcher for Grounded {
    fn estimate(&self, request: &ResearchRequest) -> Estimate {
        self.0.estimate(
            pricing::research(
                &self.0.file,
                request.prompt.len(),
                self.0.file.text.research_output_tokens,
            ),
            self.0.file.text.seconds,
        )
    }

    async fn run(
        &self,
        request: &ResearchRequest,
    ) -> Result<(Research, CallRecord), ProviderError> {
        let started = Instant::now();
        let model = &self.0.file.text.model;
        let body = json!({
            "model": model,
            "input": request.prompt,
            "tools": [{ "type": "google_search" }],
            "store": false,
        });
        let answer = self
            .0
            .interact(&body, true, Duration::from_secs(300))
            .await?;
        let block = last_text(&answer)
            .ok_or_else(|| ProviderError::BadResponse("the answer contains no text".into()))?;
        let text = block["text"].as_str().unwrap_or("");
        let notes: &[Value] = block["annotations"].as_array().map_or(&[], Vec::as_slice);
        let claims = claims_from(text, notes);
        if claims.is_empty() {
            return Err(ProviderError::BadResponse(
                "the research answer contains no statements".into(),
            ));
        }
        let summary = summary_of(&claims);

        // Each search the model ran is billed; at least one was needed to ground the answer.
        let searches = answer["steps"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|s| s["type"] == "google_search_call")
            .count()
            .max(1);
        let tokens = match usage(&answer) {
            Some((i, o)) => pricing::text_tokens(&self.0.file, i, o),
            None => pricing::text(
                &self.0.file,
                request.prompt.len(),
                self.0.file.text.research_output_tokens,
            ),
        };
        let cost = tokens + Micros(self.0.file.grounding_per_request.0 * searches as i64);
        Ok((
            Research { summary, claims },
            self.0.record(model, cost, started, &request.prompt_version),
        ))
    }
}

/// The first statement, as the summary.
pub(crate) fn summary_of(claims: &[Claim]) -> String {
    claims
        .first()
        .map(|c| c.text.chars().take(400).collect())
        .unwrap_or_default()
}

/// A line of Markdown as plain words: no heading, list marker or bold marks.
/// Headings give an empty result, because they state nothing.
fn plain(line: &str) -> String {
    let trimmed = line.trim();
    if trimmed.starts_with('#') {
        return String::new();
    }
    let mut rest = trimmed;
    loop {
        let before = rest;
        rest = rest.trim_start_matches(['-', '*', '•', '>', ' ']);
        let digits = rest.trim_start_matches(|c: char| c.is_ascii_digit());
        if digits.len() < rest.len() && (digits.starts_with(". ") || digits.starts_with(") ")) {
            rest = &digits[2..];
        }
        if rest == before {
            break;
        }
    }
    rest.replace("**", "").replace("__", "").trim().to_string()
}

/// The text split into sentences, each with the sources whose citations cover it.
pub(crate) fn claims_from(text: &str, notes: &[Value]) -> Vec<Claim> {
    let citations: Vec<(usize, usize, Source)> = notes
        .iter()
        .filter(|n| n["type"] == "url_citation")
        .filter_map(|n| {
            let url = n["url"]
                .as_str()
                .filter(|u| u.starts_with("https://") || u.starts_with("http://"))?;
            Some((
                n["start_index"].as_u64()? as usize,
                n["end_index"].as_u64()? as usize,
                Source {
                    title: n["title"].as_str().unwrap_or(url).to_string(),
                    url: url.to_string(),
                },
            ))
        })
        .collect();

    let mut claims = Vec::new();
    for (start, end) in sentences(text) {
        // Statements are at least three words; this drops headings, stray list numbers and labels.
        let Some(sentence) = text
            .get(start..end)
            .map(plain)
            .filter(|s| s.split_whitespace().count() >= 3)
        else {
            continue;
        };
        let mut sources: Vec<Source> = Vec::new();
        for (from, to, source) in &citations {
            if *from < end && *to > start && !sources.iter().any(|s| s.url == source.url) {
                sources.push(source.clone());
            }
        }
        claims.push(Claim {
            text: sentence.to_string(),
            sources,
        });
    }
    claims
}

/// Byte ranges of the sentences in `text`.
fn sentences(text: &str) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let ends = matches!(c, '.' | '!' | '?' | '।')
            && chars.peek().is_none_or(|(_, next)| next.is_whitespace());
        // A line break ends a statement too: models write lists and headings.
        let line_end = c == '\n';
        if ends || line_end {
            let end = i + c.len_utf8();
            if !text[start..end].trim().is_empty() {
                ranges.push((start, end));
            }
            start = end;
        }
    }
    if !text[start..].trim().is_empty() {
        ranges.push((start, text.len()));
    }
    ranges
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sentences_split_after_full_stops_but_not_inside_numbers() {
        let text = "It costs 3.5 dollars. Is it good? Yes! Done";
        let parts: Vec<&str> = sentences(text)
            .into_iter()
            .map(|(a, b)| text[a..b].trim())
            .collect();
        assert_eq!(
            parts,
            ["It costs 3.5 dollars.", "Is it good?", "Yes!", "Done"]
        );
        assert!(sentences("   ").is_empty());
        let marathi = "बॅटरी बदलत आहे। नवीन तंत्रज्ञान येते.";
        assert_eq!(sentences(marathi).len(), 2);
    }

    #[test]
    fn markdown_headings_and_markers_are_not_claims() {
        // The shape the live service returned: headings, bullets, bold.
        let text = "### The Thickness Bottleneck (Supporting Evidence)\n- A separator must be thinner than 30 micrometres.\n- **Thick layers** add dead weight.\n\n1. Pressure keeps contact.\n";
        let notes = vec![
            json!({ "type": "url_citation", "url": "https://a.example/x", "title": "a", "start_index": 51, "end_index": 100 }),
        ];
        let claims = claims_from(text, &notes);
        let texts: Vec<&str> = claims.iter().map(|c| c.text.as_str()).collect();
        assert_eq!(
            texts,
            [
                "A separator must be thinner than 30 micrometres.",
                "Thick layers add dead weight.",
                "Pressure keeps contact."
            ]
        );
        assert_eq!(claims[0].sources.len(), 1);
        assert!(claims[1].sources.is_empty());
        assert_eq!(
            summary_of(&claims),
            "A separator must be thinner than 30 micrometres."
        );
    }

    #[test]
    fn a_citation_covers_the_sentences_it_overlaps_and_only_web_links_count() {
        let text = "First fact is here. Second fact is here.";
        let notes = vec![
            json!({ "type": "url_citation", "url": "https://a.example/x", "title": "a", "start_index": 0, "end_index": 19 }),
            json!({ "type": "url_citation", "url": "javascript:alert(1)", "title": "bad", "start_index": 20, "end_index": 40 }),
            json!({ "type": "url_citation", "url": "https://a.example/x", "title": "a", "start_index": 0, "end_index": 5 }),
            json!({ "type": "url_citation", "url": "https://b.example/y", "start_index": 9999, "end_index": 99999 }),
        ];
        let claims = claims_from(text, &notes);
        assert_eq!(claims.len(), 2);
        assert_eq!(claims[0].sources.len(), 1, "the same link is listed once");
        assert!(
            claims[1].sources.is_empty(),
            "a link that is not a web address is dropped"
        );
    }
}
