//! From a brief to a proposed script: research the topic, then ask for a
//! storyboard that fits a schema, check it, and write it into the spec.

use serde::Serialize;
use serde_json::{Value, json};
use topslate_core::{
    Command, Flicks, MAX_SCENE_DURATION, MIN_SCENE_DURATION, Micros, Scene, SceneId,
};
use topslate_jobs::{Done, JobKind, JobSpec};
use topslate_providers::{ProviderError, Research, ResearchRequest, TextRequest, schema};

use crate::{Engine, PipelineError};

const TITLE_MAX: usize = 120;
const NARRATION_MAX: usize = 1_500;
const CALLOUT_MAX: usize = 100;
const STYLE_MAX: usize = 40;
const DEFAULT_STYLE: &str = "documentary_evidence";

#[derive(Clone, Debug, Default, Serialize)]
pub struct ResearchReport {
    pub claims: u32,
    /// Claims with no source.
    pub unsourced: u32,
    pub scenes_written: u32,
    pub made: u32,
    pub reused: u32,
    pub spent: Micros,
    /// Things the proposal got wrong that were fixed or dropped.
    pub warnings: Vec<String>,
}

/// What the brief asks research to produce.
pub(crate) struct Brief {
    pub(crate) title: String,
    pub(crate) topic: String,
    pub(crate) thesis: String,
}

impl Engine {
    pub(crate) fn brief(&self) -> Brief {
        let store = self.lock();
        let front = &store.spec().front;
        Brief {
            title: store.project().title.clone(),
            topic: front.topic.clone().unwrap_or_else(|| front.title.clone()),
            thesis: front.creator_thesis.clone(),
        }
    }

    fn research_plan(&self, brief: &Brief) -> (JobSpec, ResearchRequest) {
        let request = ResearchRequest {
            topic: brief.topic.clone(),
            thesis: brief.thesis.clone(),
            prompt: self
                .data
                .prompts
                .research
                .fill(&[("topic", &brief.topic), ("thesis", &brief.thesis)]),
            prompt_version: self.data.prompts.research.version.clone(),
        };
        let spec = JobSpec {
            kind: JobKind::Research,
            provider: self.providers.name.clone(),
            model: self.providers.models.research.clone(),
            prompt_version: request.prompt_version.clone(),
            request: json!({ "topic": request.topic, "thesis": request.thesis, "prompt": request.prompt }),
            estimate: self.providers.researcher.estimate(&request),
        };
        (spec, request)
    }

    fn storyboard_plan(
        &self,
        brief: &Brief,
        research: &str,
        scenes: u32,
        seconds: u32,
    ) -> (JobSpec, TextRequest) {
        let scenes = scenes.max(1);
        let seconds_each = (seconds / scenes).max(3);
        let words_each = (seconds_each * 12 / 5).max(8);
        let cameras: Vec<&str> = self
            .data
            .cameras
            .names()
            .filter(|name| *name != topslate_data::CameraTable::DEFAULT)
            .collect();
        let prompt = self.data.prompts.storyboard.fill(&[
            ("title", &brief.title),
            ("topic", &brief.topic),
            ("thesis", &brief.thesis),
            ("research", research),
            ("scenes", &scenes.to_string()),
            ("seconds_each", &seconds_each.to_string()),
            ("words_each", &words_each.to_string()),
            ("cameras", &cameras.join(", ")),
        ]);
        let request = TextRequest {
            prompt,
            schema: storyboard_schema(scenes),
            prompt_version: self.data.prompts.storyboard.version.clone(),
        };
        let spec = JobSpec {
            kind: JobKind::Storyboard,
            provider: self.providers.name.clone(),
            model: self.providers.models.text.clone(),
            prompt_version: request.prompt_version.clone(),
            request: json!({ "prompt": request.prompt, "schema": request.schema }),
            estimate: self.providers.text.estimate(&request),
        };
        (spec, request)
    }

    /// What research would cost now, counting only what is not done yet.
    pub fn research_estimate(&self, scenes: u32, seconds: u32) -> Result<Micros, PipelineError> {
        let brief = self.brief();
        let (research_spec, _) = self.research_plan(&brief);
        let finished = self.finished(&research_spec)?;
        let mut total = Micros::ZERO;
        let research_text = match &finished {
            Some(row) => row
                .result_json
                .as_deref()
                .and_then(|text| serde_json::from_str::<Research>(text).ok())
                .map(|r| describe(&r)),
            None => None,
        };
        if finished.is_none() {
            total += research_spec.estimate.cost;
        }
        // Before research exists, the storyboard prompt is priced at a typical length.
        let known = research_text.is_some();
        let text = research_text.unwrap_or_else(|| "x".repeat(2_500));
        let (spec, _) = self.storyboard_plan(&brief, &text, scenes, seconds);
        if !known || self.finished(&spec)?.is_none() {
            total += spec.estimate.cost;
        }
        Ok(total)
    }

    /// Researches the brief and replaces the script with a proposed one of
    /// about `scenes_wanted` scenes and `seconds_wanted` seconds. The brief
    /// is not changed, so earlier work stays valid; the script is, so any
    /// approval of the old script no longer counts.
    pub async fn research(
        &self,
        scenes_wanted: u32,
        seconds_wanted: u32,
    ) -> Result<ResearchReport, PipelineError> {
        let estimate = self.research_estimate(scenes_wanted, seconds_wanted)?;
        if estimate > Micros::ZERO {
            self.runner.check_budget(estimate)?;
        }
        let brief = self.brief();
        let mut report = ResearchReport::default();

        let (research_spec, research_request) = self.research_plan(&brief);
        let outcome = self
            .runner
            .run(research_spec, || self.fetch_research(&research_request))
            .await?;
        count(&mut report, &outcome);
        let research: Research = serde_json::from_value(outcome.result).map_err(|e| {
            PipelineError::Job(format!("the research result could not be read: {e}"))
        })?;
        self.lock()
            .put_research_json(&json!({ "research": research }).to_string())?;
        report.claims = research.claims.len() as u32;
        report.unsourced = research
            .claims
            .iter()
            .filter(|c| c.sources.is_empty())
            .count() as u32;

        let (spec, request) =
            self.storyboard_plan(&brief, &describe(&research), scenes_wanted, seconds_wanted);
        let outcome = self
            .runner
            .run(spec, || self.fetch_storyboard(&request))
            .await?;
        count(&mut report, &outcome);
        let (scenes, warnings) = self.build_scenes(&outcome.result).map_err(|reason| {
            PipelineError::Job(format!("the storyboard could not be used: {reason}"))
        })?;
        report.warnings = warnings;
        report.scenes_written = scenes.len() as u32;

        let (fps, aspect) = {
            let store = self.lock();
            (store.project().fps, store.project().aspect)
        };
        self.apply(Command::ReplaceScript {
            title: brief.title,
            fps,
            aspect,
            scenes,
        })?;
        Ok(report)
    }

    async fn fetch_research(&self, request: &ResearchRequest) -> Result<Done, ProviderError> {
        let (research, record) = self.providers.researcher.run(request).await?;
        Ok(Done {
            result: serde_json::to_value(&research).unwrap_or_default(),
            record: Some(record),
        })
    }

    /// Asks for the storyboard and checks it before it counts as an answer:
    /// one that does not fit fails the job, so it is never kept or reused.
    async fn fetch_storyboard(&self, request: &TextRequest) -> Result<Done, ProviderError> {
        let (value, record) = self.providers.text.run(request).await?;
        schema::check(&value, &request.schema).map_err(|why| {
            ProviderError::BadResponse(format!(
                "the storyboard does not fit what was asked for: {why}"
            ))
        })?;
        self.build_scenes(&value).map_err(|why| {
            ProviderError::BadResponse(format!("the storyboard cannot be used: {why}"))
        })?;
        Ok(Done {
            result: value,
            record: Some(record),
        })
    }

    /// Turns a checked storyboard into scenes. Model text is data: it is
    /// flattened to plain text, shortened, and never used as an identifier
    /// or a path; scene ids are made here.
    fn build_scenes(&self, value: &Value) -> Result<(Vec<Scene>, Vec<String>), String> {
        let items = value["scenes"].as_array().ok_or("there are no scenes")?;
        let mut warnings = Vec::new();
        let mut scenes = Vec::with_capacity(items.len());
        for (i, item) in items.iter().enumerate() {
            let number = i + 1;
            let mut text = |name: &str, max: usize| -> String {
                let (clean, cut) = tidy(item[name].as_str().unwrap_or(""), max);
                if cut {
                    warnings.push(format!("scene {number}: the {name} was longer than {max} characters and was shortened"));
                }
                clean
            };
            let title = text("title", TITLE_MAX);
            let narration = text("narration", NARRATION_MAX);
            let callout = text("callout", CALLOUT_MAX);
            if title.is_empty() || narration.is_empty() {
                return Err(format!("scene {number} has no usable title or narration"));
            }
            let asked = item["camera"].as_str().unwrap_or("").trim().to_string();
            let camera_rig = if self.data.cameras.knows(&asked) {
                asked
            } else {
                warnings.push(format!(
                    "scene {number}: there is no camera move called `{}`; the default move is used",
                    tidy(&asked, 40).0
                ));
                topslate_data::CameraTable::DEFAULT.to_string()
            };
            let seconds = item["seconds"].as_i64().unwrap_or(6);
            let duration = Flicks(
                Flicks::from_millis(seconds.saturating_mul(1_000))
                    .0
                    .clamp(MIN_SCENE_DURATION.0, MAX_SCENE_DURATION.0),
            );
            scenes.push(Scene {
                id: SceneId::new(format!("scene_{number:02}")),
                title,
                narration,
                duration,
                target_duration: duration,
                camera_rig,
                style: label(item["style"].as_str().unwrap_or("")),
                callout: (!callout.is_empty()).then_some(callout),
                picture: None,
                voice: None,
                j_cut_lead: Flicks::ZERO,
                footage: None,
            });
        }
        Ok((scenes, warnings))
    }
}

fn count(report: &mut ResearchReport, outcome: &topslate_jobs::Outcome) {
    if outcome.reused {
        report.reused += 1;
    } else {
        report.made += 1;
        report.spent += outcome.cost;
    }
}

/// The facts handed to the storyboard prompt, each marked sourced or not.
fn describe(research: &Research) -> String {
    let mut text = format!("Summary: {}\n", research.summary.trim());
    for (i, claim) in research.claims.iter().enumerate() {
        let mark = if claim.sources.is_empty() {
            "unsourced"
        } else {
            "sourced"
        };
        text.push_str(&format!("{}. [{mark}] {}\n", i + 1, claim.text.trim()));
    }
    text
}

/// The structure the storyboard must have.
pub(crate) fn storyboard_schema(scenes: u32) -> Value {
    json!({
        "type": "object",
        "required": ["scenes"],
        "properties": {
            "scenes": {
                "type": "array",
                // The model is asked for `scenes`; a little either way is accepted.
                "minItems": scenes.div_ceil(2).max(1),
                "maxItems": scenes.saturating_mul(2).max(2),
                "items": {
                    "type": "object",
                    "required": ["title", "narration", "camera", "style", "seconds"],
                    "properties": {
                        "title": { "type": "string", "minLength": 1 },
                        "narration": { "type": "string", "minLength": 1 },
                        "camera": { "type": "string" },
                        "style": { "type": "string" },
                        "callout": { "type": "string" },
                        "seconds": { "type": "integer", "minimum": 3, "maximum": 60 }
                    }
                }
            }
        }
    })
}

/// Plain one-line text of at most `max` characters; says whether it was cut.
fn tidy(text: &str, max: usize) -> (String, bool) {
    let flat: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let words = flat.split_whitespace().collect::<Vec<_>>().join(" ");
    if words.chars().count() <= max {
        (words, false)
    } else {
        (
            words
                .chars()
                .take(max)
                .collect::<String>()
                .trim_end()
                .to_string(),
            true,
        )
    }
}

/// A short label of lowercase letters, digits and underscores.
fn label(text: &str) -> String {
    let mapped: String = text
        .chars()
        .take(STYLE_MAX * 2)
        .map(|c| {
            if c.is_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    let label = mapped
        .split('_')
        .filter(|part| !part.is_empty() && part.is_ascii())
        .collect::<Vec<_>>()
        .join("_");
    if label.is_empty() {
        DEFAULT_STYLE.to_string()
    } else {
        label.chars().take(STYLE_MAX).collect()
    }
}
