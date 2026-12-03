//! Stand-in providers: deterministic, free, and offline. They write real
//! media through the helper, so everything downstream runs for real.

use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;

pub use crate::stand_in_media::StandInMedia;
use sha2::{Digest, Sha256};
use tiny_skia::{
    Color, GradientStop, LinearGradient, Paint, PathBuilder, Pixmap, Point, SpreadMode, Transform,
};
use topslate_core::{Aspect, Flicks, Micros, WordCue};
use topslate_data::ProviderFile;
use topslate_media::Ffmpeg;

use crate::{
    CallRecord, Claim, Estimate, ImageGenerator, ImageRequest, Models, MusicGenerator,
    MusicRequest, ProviderError, Providers, Research, ResearchRequest, Researcher, Source,
    SpeechRequest, SpeechSynthesizer, TextGenerator, TextRequest, TranscribeRequest, Transcriber,
    pricing,
};

/// The pace the stand-in voice speaks at, in words a minute.
const WORDS_PER_MINUTE: i64 = 156;
const MUSIC_LENGTH: Flicks = Flicks::from_millis(30_000);

/// Failures and odd answers to give before behaving normally.
#[derive(Default)]
pub struct Script {
    image_failures: VecDeque<ProviderError>,
    image_garbage_marker: Option<String>,
    speech_failures: VecDeque<ProviderError>,
    transcribe_failures: VecDeque<ProviderError>,
    music_failures: VecDeque<ProviderError>,
    text_answers: VecDeque<serde_json::Value>,
}

impl Script {
    pub fn image_fails(mut self, error: ProviderError) -> Script {
        self.image_failures.push_back(error);
        self
    }
    /// A picture whose prompt contains `marker` is answered with a web page.
    pub fn image_garbage_when(mut self, marker: &str) -> Script {
        self.image_garbage_marker = Some(marker.to_string());
        self
    }
    pub fn speech_fails(mut self, error: ProviderError) -> Script {
        self.speech_failures.push_back(error);
        self
    }
    pub fn transcribe_fails(mut self, error: ProviderError) -> Script {
        self.transcribe_failures.push_back(error);
        self
    }
    pub fn music_fails(mut self, error: ProviderError) -> Script {
        self.music_failures.push_back(error);
        self
    }
    /// The next text request is answered with `value`, whatever it asked for.
    pub fn text_returns(mut self, value: serde_json::Value) -> Script {
        self.text_answers.push_back(value);
        self
    }
}

struct Shared {
    ffmpeg: Ffmpeg,
    prices: Option<ProviderFile>,
    script: Mutex<Script>,
    /// What each stand-in recording says, by the hash of its bytes.
    spoken: Mutex<HashMap<String, String>>,
}

impl Shared {
    fn record(&self, model: &str, cost: Micros, prompt_version: &str) -> CallRecord {
        CallRecord {
            provider: "stand-in".to_string(),
            model: model.to_string(),
            cost: if self.prices.is_some() {
                cost
            } else {
                Micros::ZERO
            },
            elapsed_ms: 0,
            prompt_version: prompt_version.to_string(),
        }
    }

    fn estimate(&self, cost: impl Fn(&ProviderFile) -> Micros) -> Estimate {
        Estimate {
            cost: self.prices.as_ref().map_or(Micros::ZERO, cost),
            seconds: 0,
        }
    }

    fn model(&self, pick: impl Fn(&ProviderFile) -> &str, otherwise: &str) -> String {
        self.prices.as_ref().map_or(otherwise, pick).to_string()
    }

    fn take_failure(
        &self,
        pick: impl Fn(&mut Script) -> &mut VecDeque<ProviderError>,
    ) -> Result<(), ProviderError> {
        let mut script = self.script.lock().unwrap_or_else(|p| p.into_inner());
        pick(&mut script).pop_front().map_or(Ok(()), Err)
    }
}

/// Stand-ins that cost nothing.
pub fn providers(ffmpeg: &Ffmpeg) -> Providers {
    build(ffmpeg, None, Script::default())
}

/// Stand-ins that estimate and report the prices in `file`, without calling anything.
pub fn priced(ffmpeg: &Ffmpeg, file: &ProviderFile) -> Providers {
    build(ffmpeg, Some(file.clone()), Script::default())
}

/// Stand-ins that follow `script` first.
pub fn scripted(ffmpeg: &Ffmpeg, prices: Option<&ProviderFile>, script: Script) -> Providers {
    build(ffmpeg, prices.cloned(), script)
}

fn build(ffmpeg: &Ffmpeg, prices: Option<ProviderFile>, script: Script) -> Providers {
    let models = match &prices {
        Some(file) => Models {
            image: file.image.model.clone(),
            speech: file.speech.model.clone(),
            transcribe: file.transcribe.model.clone(),
            music: file.music.model.clone(),
            research: file.text.model.clone(),
            text: file.text.model.clone(),
        },
        None => Models {
            image: "stand-in-image".into(),
            speech: "stand-in-voice".into(),
            transcribe: "stand-in-ears".into(),
            music: "stand-in-music".into(),
            research: "stand-in-research".into(),
            text: "stand-in-text".into(),
        },
    };
    let shared = Arc::new(Shared {
        ffmpeg: ffmpeg.clone(),
        prices,
        script: Mutex::new(script),
        spoken: Mutex::new(HashMap::new()),
    });
    let stand_in = Arc::new(StandIn(shared));
    Providers {
        name: "stand-in".to_string(),
        models,
        image: stand_in.clone(),
        speech: stand_in.clone(),
        transcriber: stand_in.clone(),
        music: stand_in.clone(),
        researcher: stand_in.clone(),
        text: stand_in,
        // The slow placeholders keep each job in a small file, so a job one program started is
        // finished by the next; ready after three checks, as a real provider's would take a while.
        media: Some(Arc::new(StandInMedia::new(
            ffmpeg.clone(),
            std::env::temp_dir().join("studio-stand-in-jobs"),
            3,
        ))),
    }
}

struct StandIn(Arc<Shared>);

fn hash(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn word_count(text: &str) -> usize {
    text.split_whitespace().count()
}

fn spoken_length(words: usize) -> Flicks {
    Flicks::from_millis((words as i64 * 60_000 / WORDS_PER_MINUTE).max(500))
}

fn failed(e: impl std::fmt::Display) -> ProviderError {
    ProviderError::BadResponse(format!("the stand-in could not write its answer: {e}"))
}

/// A picture that differs with the prompt: a two-colour gradient and a disc.
fn picture_for(prompt: &str, aspect: Aspect) -> Result<Vec<u8>, ProviderError> {
    let seed = hash(prompt.as_bytes());
    let (w, h) = match aspect {
        Aspect::Landscape => (1280, 720),
        Aspect::Vertical => (720, 1280),
    };
    let mut pixmap = Pixmap::new(w, h).ok_or_else(|| failed("no canvas"))?;
    let colour = |i: usize| Color::from_rgba8(seed[i], seed[i + 1], seed[i + 2], 255);
    let mut paint = Paint {
        shader: LinearGradient::new(
            Point::from_xy(0.0, 0.0),
            Point::from_xy(w as f32, h as f32),
            vec![
                GradientStop::new(0.0, colour(0)),
                GradientStop::new(1.0, colour(3)),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        )
        .ok_or_else(|| failed("no gradient"))?,
        ..Paint::default()
    };
    pixmap.fill_rect(
        tiny_skia::Rect::from_xywh(0.0, 0.0, w as f32, h as f32)
            .ok_or_else(|| failed("no rect"))?,
        &paint,
        Transform::identity(),
        None,
    );
    paint.set_color(colour(6));
    paint.anti_alias = true;
    let mut path = PathBuilder::new();
    let (x, y) = (
        w as f32 * (0.25 + f32::from(seed[9]) / 510.0),
        h as f32 * (0.25 + f32::from(seed[10]) / 510.0),
    );
    path.push_circle(x, y, w.min(h) as f32 * 0.18);
    if let Some(path) = path.finish() {
        pixmap.fill_path(
            &path,
            &paint,
            tiny_skia::FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
    pixmap.encode_png().map_err(failed)
}

#[async_trait]
impl ImageGenerator for StandIn {
    fn estimate(&self, request: &ImageRequest) -> Estimate {
        self.0.estimate(|f| pricing::image(f, request.size))
    }

    async fn run(&self, request: &ImageRequest, out: &Path) -> Result<CallRecord, ProviderError> {
        self.0.take_failure(|s| &mut s.image_failures)?;
        let garbage = {
            let script = self.0.script.lock().unwrap_or_else(|p| p.into_inner());
            script
                .image_garbage_marker
                .as_ref()
                .is_some_and(|marker| request.prompt.contains(marker.as_str()))
        };
        let bytes = if garbage {
            b"<html><body><h1>503 Service Unavailable</h1></body></html>".to_vec()
        } else {
            picture_for(&request.prompt, request.aspect)?
        };
        tokio::fs::write(out, bytes).await.map_err(failed)?;
        let cost = ImageGenerator::estimate(self, request).cost;
        Ok(self.0.record(
            &self.0.model(|f| &f.image.model, "stand-in-image"),
            cost,
            &request.prompt_version,
        ))
    }
}

#[async_trait]
impl SpeechSynthesizer for StandIn {
    fn estimate(&self, request: &SpeechRequest) -> Estimate {
        self.0
            .estimate(|f| pricing::speech(f, word_count(&request.text)))
    }

    async fn run(&self, request: &SpeechRequest, out: &Path) -> Result<CallRecord, ProviderError> {
        self.0.take_failure(|s| &mut s.speech_failures)?;
        let seed = hash(request.text.as_bytes());
        let tone = 180 + u32::from(seed[0]);
        let (ffmpeg, out_path) = (self.0.ffmpeg.clone(), out.to_path_buf());
        let length = spoken_length(word_count(&request.text));
        tokio::task::spawn_blocking(move || ffmpeg.test_tone(&out_path, length, tone))
            .await
            .map_err(failed)?
            .map_err(failed)?;
        let bytes = tokio::fs::read(out).await.map_err(failed)?;
        self.0
            .spoken
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .insert(hex(&hash(&bytes)), request.text.clone());
        let cost = SpeechSynthesizer::estimate(self, request).cost;
        Ok(self.0.record(
            &self.0.model(|f| &f.speech.model, "stand-in-voice"),
            cost,
            &request.prompt_version,
        ))
    }
}

#[async_trait]
impl Transcriber for StandIn {
    fn estimate(&self, request: &TranscribeRequest) -> Estimate {
        self.0.estimate(|f| pricing::transcribe(f, request.length))
    }

    async fn run(
        &self,
        request: &TranscribeRequest,
    ) -> Result<(Vec<WordCue>, CallRecord), ProviderError> {
        self.0.take_failure(|s| &mut s.transcribe_failures)?;
        let bytes = tokio::fs::read(&request.audio).await.map_err(failed)?;
        let text = self
            .0
            .spoken
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(&hex(&hash(&bytes)))
            .cloned()
            .ok_or_else(|| {
                ProviderError::Unsupported("the stand-in can only hear recordings it made".into())
            })?;
        // Words spread evenly over the recording, each a little shorter
        // than its share so there are small gaps between them.
        let words: Vec<&str> = text.split_whitespace().collect();
        let share = request.length.0 / words.len().max(1) as i64;
        let cues = words
            .iter()
            .enumerate()
            .map(|(i, word)| WordCue {
                word: (*word).to_string(),
                start: Flicks(share * i as i64),
                end: Flicks(share * i as i64 + share * 9 / 10),
            })
            .collect();
        let cost = Transcriber::estimate(self, request).cost;
        Ok((
            cues,
            self.0.record(
                &self.0.model(|f| &f.transcribe.model, "stand-in-ears"),
                cost,
                "transcribe.v1",
            ),
        ))
    }
}

#[async_trait]
impl MusicGenerator for StandIn {
    fn estimate(&self, _request: &MusicRequest) -> Estimate {
        self.0.estimate(pricing::music)
    }

    async fn run(&self, request: &MusicRequest, out: &Path) -> Result<CallRecord, ProviderError> {
        self.0.take_failure(|s| &mut s.music_failures)?;
        let (ffmpeg, out_path) = (self.0.ffmpeg.clone(), out.to_path_buf());
        tokio::task::spawn_blocking(move || ffmpeg.test_tone(&out_path, MUSIC_LENGTH, 110))
            .await
            .map_err(failed)?
            .map_err(failed)?;
        let cost = MusicGenerator::estimate(self, request).cost;
        Ok(self.0.record(
            &self.0.model(|f| &f.music.model, "stand-in-music"),
            cost,
            &request.prompt_version,
        ))
    }
}

#[async_trait]
impl Researcher for StandIn {
    fn estimate(&self, request: &ResearchRequest) -> Estimate {
        let chars = request.topic.len() + request.thesis.len() + 2_000;
        self.0
            .estimate(|f| pricing::research(f, chars, f.text.research_output_tokens))
    }

    async fn run(
        &self,
        request: &ResearchRequest,
    ) -> Result<(Research, CallRecord), ProviderError> {
        let research = Research {
            summary: format!("Stand-in research on {}.", request.topic),
            claims: vec![
                Claim {
                    text: format!("{} is well documented.", request.topic),
                    sources: vec![Source {
                        title: "Example source".into(),
                        url: "https://example.com/source".into(),
                    }],
                },
                Claim {
                    text: request.thesis.clone(),
                    sources: vec![],
                },
            ],
        };
        let cost = Researcher::estimate(self, request).cost;
        Ok((
            research,
            self.0.record(
                &self.0.model(|f| &f.text.model, "stand-in-research"),
                cost,
                &request.prompt_version,
            ),
        ))
    }
}

#[async_trait]
impl TextGenerator for StandIn {
    fn estimate(&self, request: &TextRequest) -> Estimate {
        self.0
            .estimate(|f| pricing::text(f, request.prompt.len(), f.text.script_output_tokens))
    }

    async fn run(
        &self,
        request: &TextRequest,
    ) -> Result<(serde_json::Value, CallRecord), ProviderError> {
        let scripted = self
            .0
            .script
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .text_answers
            .pop_front();
        let value = scripted.unwrap_or_else(|| smallest_fit(&request.schema));
        let cost = TextGenerator::estimate(self, request).cost;
        Ok((
            value,
            self.0.record(
                &self.0.model(|f| &f.text.model, "stand-in-text"),
                cost,
                &request.prompt_version,
            ),
        ))
    }
}

/// The smallest value that fits a JSON schema: required fields only, the
/// fewest array items allowed, minimum numbers, the first allowed choice.
pub fn smallest_fit(schema: &serde_json::Value) -> serde_json::Value {
    use serde_json::{Value, json};
    if let Some(first) = schema["enum"].as_array().and_then(|e| e.first()) {
        return first.clone();
    }
    match schema["type"].as_str().unwrap_or("object") {
        "object" => {
            let mut out = serde_json::Map::new();
            for name in schema["required"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                out.insert(name.to_string(), smallest_fit(&schema["properties"][name]));
            }
            Value::Object(out)
        }
        "array" => {
            let count = schema["minItems"].as_u64().unwrap_or(0) as usize;
            Value::Array((0..count).map(|_| smallest_fit(&schema["items"])).collect())
        }
        "integer" => json!(schema["minimum"].as_i64().unwrap_or(0)),
        "number" => json!(schema["minimum"].as_f64().unwrap_or(0.0)),
        "boolean" => json!(false),
        _ => json!("stand-in"),
    }
}
