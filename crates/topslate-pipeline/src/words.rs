//! Hearing the words of the creator's own videos (D5).
//!
//! A long video is heard in pieces, each ending at a quiet moment, so that no
//! piece is too long for the recogniser and none ends inside a word. Each
//! piece is one job, so hearing a video again costs and takes nothing. The
//! words are kept under the video's own name (its hash) with their times in
//! the file, whatever clips are later cut from it.

use std::io::Read;
use std::path::PathBuf;

use serde::Serialize;
use serde_json::json;
use topslate_core::{AssetHash, Flicks, Micros, WordCue};
use topslate_jobs::{Done, JobError, JobKind, JobSpec, idempotency_key};
use topslate_providers::TranscribeRequest;
use topslate_store::{AssetOrigin, TranscriptSource};
use ulid::Ulid;

use crate::plan::TRANSCRIBE_PROMPT_VERSION;
use crate::{Engine, EstimateLine, EstimateReport, PipelineError};

/// The loudness of a video's sound is measured in steps of this length.
const STEP_MS: i64 = 20;
/// A quiet moment is this many steps long (200 ms).
const QUIET_STEPS: usize = 10;

/// What was heard in one video.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct HeardVideo {
    pub asset: AssetHash,
    /// The name the video was imported under.
    pub name: String,
    pub length: Flicks,
    pub words: usize,
    /// How many pieces it was heard in.
    pub pieces: usize,
    /// Something the person should know, such as "it has no sound".
    pub note: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct TranscribeReport {
    pub videos: Vec<HeardVideo>,
    /// Pieces heard now, and pieces an earlier run had already heard.
    pub made: u32,
    pub reused: u32,
    pub spent: Micros,
}

/// Where a long sound is divided: about every `piece`, at the quietest moment
/// within `search` either side. `loudness` holds one value per step of
/// `STEP_MS`. The last piece takes what is left, so it may be a little longer.
pub fn split_points(loudness: &[f32], total: Flicks, piece: Flicks, search: Flicks) -> Vec<Flicks> {
    let step = Flicks::from_millis(STEP_MS).0;
    let mut points = Vec::new();
    let mut at = 0_i64;
    while total.0 - at > piece.0 + search.0 {
        let target = at + piece.0;
        let first = ((target - search.0).max(at + step) / step) as usize;
        let last = (((target + search.0) / step) as usize).min(loudness.len());
        // The start of the quietest run of steps; its middle is where the piece ends.
        let quietest = (first..last.saturating_sub(QUIET_STEPS).max(first + 1))
            .min_by(|a, b| {
                let sum = |from: &usize| -> f32 {
                    loudness[*from..(*from + QUIET_STEPS).min(loudness.len())]
                        .iter()
                        .sum()
                };
                // Equally quiet: the one nearest the wanted length.
                let near = |from: &usize| (*from as i64 * step - target).abs();
                sum(a)
                    .partial_cmp(&sum(b))
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then(near(a).cmp(&near(b)))
            })
            .unwrap_or(first);
        let point = (quietest + QUIET_STEPS / 2) as i64 * step;
        if point <= at || point >= total.0 {
            break;
        }
        points.push(Flicks(point));
        at = point;
    }
    points
}

/// One piece of a video to hear.
struct Piece {
    from: Flicks,
    to: Flicks,
    spec: JobSpec,
}

impl Engine {
    /// The imported videos, with where each file is.
    fn videos_to_hear(&self) -> Result<Vec<(AssetHash, String, PathBuf)>, PipelineError> {
        let store = self.lock();
        let mut videos = Vec::new();
        for stored in store.assets()? {
            if !matches!(stored.origin, AssetOrigin::Imported { .. }) {
                continue;
            }
            let is_video = store
                .probe_json(&stored.hash)?
                .and_then(|json| serde_json::from_str::<serde_json::Value>(&json).ok())
                .is_some_and(|probe| probe["kind"] == "video");
            if let (true, Some(path)) = (is_video, store.asset_path(&stored.hash)) {
                videos.push((stored.hash, stored.original_name, path));
            }
        }
        Ok(videos)
    }

    /// How loud a video's sound is, step by step.
    fn loudness_of(&self, path: &std::path::Path) -> Result<Vec<f32>, PipelineError> {
        let mut stream = self.ffmpeg.decode_audio(path)?;
        // 48 kHz, two channels, 32-bit floats: eight bytes a frame.
        let step_bytes = (48 * STEP_MS) as usize * 8;
        let mut block = vec![0_u8; step_bytes * 50];
        let mut loudness = Vec::new();
        let mut held = 0;
        loop {
            let read = stream.read(&mut block[held..])?;
            held += read;
            let whole = held - held % step_bytes;
            for step in block[..whole].chunks_exact(step_bytes) {
                let energy: f32 = step
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|b| f32::from_le_bytes(*b))
                    .map(|v| v * v)
                    .sum();
                loudness.push(energy);
            }
            block.copy_within(whole..held, 0);
            held -= whole;
            if read == 0 {
                break;
            }
        }
        Ok(loudness)
    }

    /// The pieces a video is heard in, each with the job that hears it.
    fn pieces_of(
        &self,
        asset: &AssetHash,
        path: &std::path::Path,
        length: Flicks,
        language: &Option<String>,
    ) -> Result<Vec<Piece>, PipelineError> {
        let footage = &self.data.footage;
        let points = if length.0 > footage.piece.0 + footage.search.0 {
            split_points(
                &self.loudness_of(path)?,
                length,
                footage.piece,
                footage.search,
            )
        } else {
            Vec::new()
        };
        let mut edges = vec![Flicks::ZERO];
        edges.extend(points);
        edges.push(length);
        Ok(edges
            .windows(2)
            .map(|pair| {
                let (from, to) = (pair[0], pair[1]);
                let estimate = self.providers.transcriber.estimate(&TranscribeRequest {
                    audio: PathBuf::new(),
                    length: to - from,
                    language: language.clone(),
                });
                Piece {
                    from,
                    to,
                    spec: JobSpec {
                        kind: JobKind::Transcribe,
                        provider: self.providers.name.clone(),
                        model: self.providers.models.transcribe.clone(),
                        prompt_version: TRANSCRIBE_PROMPT_VERSION.to_string(),
                        // The piece is named by the video and its own times, never by where
                        // a file happens to be.
                        request: json!({
                            "footage": asset.as_str(),
                            "from": from.0,
                            "to": to.0,
                            "language": language,
                        }),
                        estimate,
                    },
                }
            })
            .collect())
    }

    /// The length of a video's sound, or why it cannot be heard.
    fn hearable(&self, asset: &AssetHash) -> Result<Result<Flicks, String>, PipelineError> {
        let probe = self.probe_asset(asset)?;
        Ok(match (probe.sample_rate, probe.duration) {
            (None, _) => Err("it has no sound".to_string()),
            (_, None) => Err("its length is not known".to_string()),
            (Some(_), Some(length)) => Ok(length),
        })
    }

    /// What hearing the videos that have not been heard yet would cost.
    pub fn estimate_footage_words(
        &self,
        language: &Option<String>,
    ) -> Result<EstimateReport, PipelineError> {
        let (mut count, mut cost, mut seconds) = (0, Micros::ZERO, 0);
        for (asset, _, path) in self.videos_to_hear()? {
            let Ok(length) = self.hearable(&asset)? else {
                continue;
            };
            for piece in self.pieces_of(&asset, &path, length, language)? {
                if self
                    .lock()
                    .succeeded_job_with_key(&idempotency_key(&piece.spec))?
                    .is_none()
                {
                    count += 1;
                    cost += piece.spec.estimate.cost;
                    seconds += piece.spec.estimate.seconds;
                }
            }
        }
        let lines = if count > 0 {
            vec![EstimateLine {
                kind: JobKind::Transcribe,
                count,
                cost,
            }]
        } else {
            Vec::new()
        };
        Ok(EstimateReport {
            lines,
            total: cost,
            seconds,
        })
    }

    /// Hears the words of every imported video and keeps them with the project.
    pub async fn transcribe_footage(
        &self,
        language: Option<String>,
    ) -> Result<TranscribeReport, PipelineError> {
        let mut report = TranscribeReport::default();
        let work = self.lock().cache_dir().join("work");
        std::fs::create_dir_all(&work)?;
        for (asset, name, path) in self.videos_to_hear()? {
            let length = match self.hearable(&asset)? {
                Ok(length) => length,
                Err(why) => {
                    report.videos.push(HeardVideo {
                        asset,
                        name,
                        length: Flicks::ZERO,
                        words: 0,
                        pieces: 0,
                        note: Some(why),
                    });
                    continue;
                }
            };
            let pieces = self.pieces_of(&asset, &path, length, &language)?;
            let mut words: Vec<WordCue> = Vec::new();
            for piece in &pieces {
                let wav = work.join(format!(".words-{}.wav", Ulid::generate()));
                let request = TranscribeRequest {
                    audio: wav.clone(),
                    length: piece.to - piece.from,
                    language: language.clone(),
                };
                let outcome = self
                    .runner
                    .run(piece.spec.clone(), || async {
                        // Cut out only when the piece really has to be heard.
                        self.ffmpeg
                            .extract_audio(&path, piece.from, piece.to - piece.from, &wav)
                            .map_err(|e| {
                                topslate_providers::ProviderError::BadResponse(format!(
                                    "the sound could not be cut out: {e}"
                                ))
                            })?;
                        let (cues, record) = self.providers.transcriber.run(&request).await?;
                        Ok(Done {
                            result: json!({ "cues": cues }),
                            record: Some(record),
                        })
                    })
                    .await;
                let _ = std::fs::remove_file(&wav);
                let outcome = outcome.map_err(|e| match e {
                    JobError::Failed(reason) => PipelineError::Job(format!(
                        "the words of `{name}` could not be heard: {reason}"
                    )),
                    other => other.into(),
                })?;
                if outcome.reused {
                    report.reused += 1;
                } else {
                    report.made += 1;
                    report.spent += outcome.cost;
                }
                let heard: Vec<WordCue> = serde_json::from_value(outcome.result["cues"].clone())
                    .map_err(|e| PipelineError::Data(format!("the heard words: {e}")))?;
                // Times in a piece count from its start; in the video, from the video's.
                for cue in heard {
                    let start =
                        Flicks((piece.from.0 + cue.start.0).clamp(piece.from.0, piece.to.0));
                    let end = Flicks((piece.from.0 + cue.end.0).clamp(start.0, piece.to.0));
                    let after_last = words.last().is_none_or(|w| start >= w.start);
                    if end > start && after_last && !cue.word.trim().is_empty() {
                        words.push(WordCue {
                            word: cue.word,
                            start,
                            end,
                        });
                    }
                }
            }
            self.lock()
                .put_transcript(&asset, &words, TranscriptSource::Transcribed)?;
            report.videos.push(HeardVideo {
                asset,
                name,
                length,
                words: words.len(),
                pieces: pieces.len(),
                note: None,
            });
        }
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(seconds: i64) -> Flicks {
        Flicks::from_millis(seconds * 1_000)
    }

    /// Loud everywhere but for half a second starting at each of `quiet_at` (seconds).
    fn sound(total_s: i64, quiet_at: &[f64]) -> Vec<f32> {
        let steps = (total_s * 1_000 / STEP_MS) as usize;
        (0..steps)
            .map(|n| {
                let at = n as f64 * STEP_MS as f64 / 1_000.0;
                if quiet_at.iter().any(|q| (*q..*q + 0.5).contains(&at)) {
                    0.0
                } else {
                    1.0
                }
            })
            .collect()
    }

    #[test]
    fn a_long_sound_is_divided_at_quiet_moments_near_each_piece_length() {
        // Ten minutes, pieces of two, quiet at 1:55, 4:07 and 6:01 (and at 3:00, too far to use).
        let loud = sound(600, &[115.0, 180.0, 247.0, 361.0]);
        let points = split_points(&loud, s(600), s(120), s(15));
        let seconds: Vec<f64> = points
            .iter()
            .map(|p| p.to_millis() as f64 / 1_000.0)
            .collect();
        assert_eq!(seconds.len(), 4, "{seconds:?}");
        assert!((seconds[0] - 115.25).abs() < 0.2, "{seconds:?}");
        assert!((seconds[1] - 247.25).abs() < 0.2, "{seconds:?}");
        assert!((seconds[2] - 361.25).abs() < 0.2, "{seconds:?}");
        // Nothing quiet near 8:01: the piece ends at its wanted length.
        assert!((seconds[3] - 481.25).abs() < 0.5, "{seconds:?}");
    }

    #[test]
    fn a_short_sound_is_one_piece_and_the_last_piece_takes_what_is_left() {
        assert!(split_points(&sound(100, &[50.0]), s(100), s(120), s(15)).is_empty());
        assert!(split_points(&sound(134, &[110.0]), s(134), s(120), s(15)).is_empty());
        // 4:10 in pieces of two minutes: one division, and a last piece of 2:10.
        let points = split_points(&sound(250, &[120.0, 240.0]), s(250), s(120), s(15));
        assert_eq!(points.len(), 1, "{points:?}");
    }
}
