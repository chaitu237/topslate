//! Making the pictures, voices, word timings and music, and fitting the
//! scenes to their voices.

use std::fs;
use std::future::Future;
use std::path::PathBuf;
use std::sync::Mutex;

use futures::future::{join, join_all};
use serde_json::json;
use topslate_core::{
    AssetHash, Clip, ClipId, Command, Flicks, Fps, MAX_SCENE_DURATION, MIN_SCENE_DURATION, Micros,
    Scene, SceneId, Track, TrackId, TrackKind, WordCue, align_to_script, estimate_word_cues,
};
use topslate_jobs::{Done, JobError, Outcome};
use topslate_media::MediaKind;
use topslate_providers::{
    ImageRequest, MusicRequest, ProviderError, SpeechRequest, TranscribeRequest,
};
use topslate_store::{AssetOrigin, TranscriptSource};
use ulid::Ulid;

use crate::{Engine, GenerateReport, Options, PipelineError};

const MUSIC_FADE: Flicks = Flicks::from_millis(2_000);
const MUSIC_TRACK: &str = "music";

/// Why a step stopped. `Stop` ends the whole run; `Failed` only that step.
enum Halt {
    Stop(PipelineError),
    Failed(String),
}

#[derive(Default)]
struct Tally {
    made: u32,
    reused: u32,
    spent: Micros,
    failed: Vec<(SceneId, String)>,
    clamped: Vec<SceneId>,
    voice_checks: Vec<(SceneId, Vec<topslate_core::Mismatch>)>,
    /// Scenes whose voice was not compared with the script this time, and why.
    unchecked: Vec<(SceneId, &'static str)>,
}

fn halt(error: JobError, what: &str) -> Halt {
    match error {
        JobError::Failed(reason) => Halt::Failed(format!("the {what} could not be made: {reason}")),
        other => Halt::Stop(other.into()),
    }
}

fn asset_of(outcome: &Outcome) -> Result<AssetHash, Halt> {
    outcome.result["asset"]
        .as_str()
        .and_then(AssetHash::parse)
        .ok_or_else(|| Halt::Failed("a finished job did not name its file".to_string()))
}

impl Engine {
    /// Does all the paid work that is not done yet, then fits scene lengths
    /// and the music to the result. Stops before spending anything when the
    /// estimate would cross a spend cap.
    pub async fn generate(&self, options: &Options) -> Result<GenerateReport, PipelineError> {
        self.sync_spec()?;
        let estimate = self.estimate(options)?;
        if estimate.total > Micros::ZERO {
            self.runner.check_budget(estimate.total)?;
        }
        let (project, thesis) = {
            let store = self.lock();
            (
                store.project().clone(),
                store.spec().front.creator_thesis.clone(),
            )
        };
        let tally = Mutex::new(Tally::default());

        let scenes = join_all(project.sequence.scenes.iter().map(|scene| {
            self.scene_work(scene, options, &thesis, project.aspect, project.fps, &tally)
        }));
        // Music takes longest, so it is asked for first.
        let (music, scene_results) = join(
            self.music_work(&project.title, &thesis, options, &tally),
            scenes,
        )
        .await;

        let mut stop = None;
        for result in scene_results {
            if let Err(e) = result {
                stop.get_or_insert(e);
            }
        }
        let music = match music {
            Ok(asset) => asset,
            Err(e) => {
                stop.get_or_insert(e);
                None
            }
        };
        if let Some(e) = stop {
            return Err(e);
        }
        if let Some(asset) = music {
            self.lay_music(&asset)?;
        }

        let tally = tally.into_inner().unwrap_or_else(|p| p.into_inner());
        let store = self.lock();
        let mut caption_source = Vec::new();
        for scene in &store.project().sequence.scenes {
            if let Some(voice) = &scene.voice
                && let Some((_, source)) = store.transcript(voice)?
            {
                caption_source.push((scene.id.clone(), source));
            }
        }
        // Asked to be strict: a word never heard, or a number said differently, fails the scene.
        let mut failed = tally.failed;
        if options.voice_check == crate::VoiceCheck::Block {
            for (scene, found) in &tally.voice_checks {
                let serious: Vec<String> = found
                    .iter()
                    .filter_map(|m| match m {
                        topslate_core::Mismatch::Missing { word } => {
                            Some(format!("\"{word}\" was not heard"))
                        }
                        topslate_core::Mismatch::Changed {
                            script,
                            heard,
                            number: true,
                        } => Some(format!(
                            "the script says \"{script}\" but \"{heard}\" was heard"
                        )),
                        _ => None,
                    })
                    .collect();
                if !serious.is_empty() {
                    failed.push((
                        scene.clone(),
                        format!(
                            "the voice does not say what the script says: {}. Change the narration or the voice, or allow it with --voice-check warn",
                            serious.join("; ")
                        ),
                    ));
                }
            }
            // Strict means heard and compared: a voice nobody listened to cannot pass.
            for (scene, why) in &tally.unchecked {
                failed.push((
                    scene.clone(),
                    format!(
                        "the voice could not be checked against the script because {why}. Run again with --transcribe, or allow it with --voice-check warn"
                    ),
                ));
            }
        }
        Ok(GenerateReport {
            spent: tally.spent,
            made: tally.made,
            reused: tally.reused,
            failed,
            clamped: tally.clamped,
            caption_source,
            voice_checks: tally.voice_checks,
        })
    }

    async fn scene_work(
        &self,
        scene: &Scene,
        options: &Options,
        thesis: &str,
        aspect: topslate_core::Aspect,
        fps: Fps,
        tally: &Mutex<Tally>,
    ) -> Result<(), PipelineError> {
        // A clip of the creator's own video brings its own picture and sound.
        if scene.footage.is_some() {
            return Ok(());
        }
        let plan = self.plan_scene(scene, options, thesis, aspect);
        let picture = self.picture_work(&scene.id, plan.image, plan.image_request, tally);
        let voice = self.voice_work(scene, plan.speech, options, fps, tally);
        let (picture, voice) = join(picture, voice).await;
        for result in [picture, voice] {
            match result {
                Ok(()) => {}
                Err(Halt::Failed(reason)) => tally
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .failed
                    .push((scene.id.clone(), reason)),
                Err(Halt::Stop(e)) => return Err(e),
            }
        }
        Ok(())
    }

    async fn run_job<F, Fut>(
        &self,
        spec: topslate_jobs::JobSpec,
        what: &str,
        tally: &Mutex<Tally>,
        work: F,
    ) -> Result<Outcome, Halt>
    where
        F: Fn() -> Fut,
        Fut: Future<Output = Result<Done, ProviderError>>,
    {
        let outcome = self
            .runner
            .run(spec, work)
            .await
            .map_err(|e| halt(e, what))?;
        count(tally, &outcome);
        Ok(outcome)
    }

    async fn picture_work(
        &self,
        scene: &SceneId,
        spec: topslate_jobs::JobSpec,
        request: ImageRequest,
        tally: &Mutex<Tally>,
    ) -> Result<(), Halt> {
        let outcome = self
            .run_job(spec, "picture", tally, || self.fetch_image(&request))
            .await?;
        let picture = asset_of(&outcome)?;
        self.apply(Command::SetScenePicture {
            scene: scene.clone(),
            picture: Some(picture),
        })
        .map_err(Halt::Stop)
    }

    async fn voice_work(
        &self,
        scene: &Scene,
        speech: Option<(topslate_jobs::JobSpec, SpeechRequest)>,
        options: &Options,
        fps: Fps,
        tally: &Mutex<Tally>,
    ) -> Result<(), Halt> {
        let Some((spec, request)) = speech else {
            return Ok(());
        };
        let outcome = self
            .run_job(spec, "voice", tally, || self.fetch_speech(&request))
            .await?;
        let voice = asset_of(&outcome)?;
        self.apply(Command::SetSceneVoice {
            scene: scene.id.clone(),
            voice: Some(voice.clone()),
        })
        .map_err(Halt::Stop)?;

        let length = self
            .probe_asset(&voice)
            .map_err(Halt::Stop)?
            .duration
            .ok_or_else(|| Halt::Failed("the voice recording has no length".to_string()))?;

        // The scene lasts as long as its voice plus a short pad, rounded up
        // to a whole frame, within the allowed range.
        let frame = Flicks::from_frames(1, fps).0;
        let wanted = length + options.pad;
        let rounded = Flicks((wanted.0 + frame - 1) / frame * frame);
        if rounded > MAX_SCENE_DURATION {
            tally
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .clamped
                .push(scene.id.clone());
        }
        self.apply(Command::SetSceneDuration {
            scene: scene.id.clone(),
            duration: Flicks(rounded.0.clamp(MIN_SCENE_DURATION.0, MAX_SCENE_DURATION.0)),
        })
        .map_err(Halt::Stop)?;

        self.captions_for(&scene.id, &voice, &scene.narration, length, options, tally)
            .await
            .map_err(Halt::Stop)
    }

    /// Word timings for a voice: heard by a transcriber when possible, else
    /// spread over the script. An estimate never replaces a heard timing.
    async fn captions_for(
        &self,
        scene: &SceneId,
        voice: &AssetHash,
        narration: &str,
        length: Flicks,
        options: &Options,
        tally: &Mutex<Tally>,
    ) -> Result<(), PipelineError> {
        let max_timed =
            Flicks::from_millis(i64::from(self.data.gemini.transcribe.max_timed_minutes) * 60_000);
        let unchecked = if !options.transcribe {
            "word timings are switched off"
        } else if length > max_timed {
            "the voice is too long to be listened to"
        } else {
            "the voice could not be listened to"
        };
        if options.transcribe && length <= max_timed {
            let spec = self.transcribe_spec(voice, length, &options.language);
            let audio = self.lock().asset_path(voice).ok_or_else(|| {
                PipelineError::Data(format!("the file {voice} is missing from the project"))
            })?;
            let request = TranscribeRequest {
                audio,
                length,
                language: options.language.clone(),
            };
            match self
                .run_job(spec, "word timings", tally, || {
                    self.fetch_transcript(&request)
                })
                .await
            {
                Ok(outcome) => {
                    if let Ok(heard) =
                        serde_json::from_value::<Vec<WordCue>>(outcome.result["cues"].clone())
                    {
                        // Captions show the script's words; the heard words only give the timing.
                        // Whatever does not line up is reported, because it usually means the
                        // voice did not say what the script says.
                        let aligned = align_to_script(narration, &heard, length);
                        if !aligned.cues.is_empty() {
                            self.lock().put_transcript(
                                voice,
                                &aligned.cues,
                                TranscriptSource::Transcribed,
                            )?;
                            if !aligned.mismatches.is_empty() {
                                tally
                                    .lock()
                                    .unwrap_or_else(|p| p.into_inner())
                                    .voice_checks
                                    .push((scene.clone(), aligned.mismatches));
                            }
                            return Ok(());
                        }
                    }
                }
                Err(Halt::Stop(e)) => return Err(e),
                Err(Halt::Failed(_)) => {}
            }
        }
        tally
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .unchecked
            .push((scene.clone(), unchecked));
        let have = self.lock().transcript(voice)?;
        if have.is_none() {
            let cues = estimate_word_cues(narration, length);
            self.lock()
                .put_transcript(voice, &cues, TranscriptSource::Estimated)?;
        }
        Ok(())
    }

    async fn music_work(
        &self,
        title: &str,
        thesis: &str,
        options: &Options,
        tally: &Mutex<Tally>,
    ) -> Result<Option<AssetHash>, PipelineError> {
        if !options.music {
            return Ok(None);
        }
        let (spec, request) = self.music_plan(title, thesis);
        let result = async {
            let outcome = self
                .run_job(spec, "music", tally, || self.fetch_music(&request))
                .await?;
            asset_of(&outcome)
        }
        .await;
        match result {
            Ok(asset) => Ok(Some(asset)),
            Err(Halt::Stop(e)) => Err(e),
            Err(Halt::Failed(reason)) => {
                tally
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .failed
                    .push((SceneId::new("music"), reason));
                Ok(None)
            }
        }
    }

    /// Lays the music track end to end across the whole video.
    fn lay_music(&self, asset: &AssetHash) -> Result<(), PipelineError> {
        let length = self
            .probe_asset(asset)?
            .duration
            .filter(|l| *l >= Flicks::from_millis(1_000))
            .ok_or_else(|| PipelineError::Job("the music track is too short to use".to_string()))?;
        let (total, existing) = {
            let store = self.lock();
            let sequence = &store.project().sequence;
            (
                sequence.total_duration(),
                sequence
                    .tracks
                    .iter()
                    .find(|t| t.id.as_str() == MUSIC_TRACK)
                    .cloned(),
            )
        };
        let wanted = music_track(asset, length, total);
        if existing.as_ref() == Some(&wanted) {
            return Ok(());
        }
        if existing.is_some() {
            self.apply(Command::RemoveTrack {
                track: TrackId::new(MUSIC_TRACK),
            })?;
        }
        let index = self.lock().project().sequence.tracks.len();
        self.apply(Command::AddTrack {
            index,
            track: wanted,
        })
    }

    // ---- provider calls: each writes a file, which is checked before it is kept

    pub(crate) fn incoming_file(&self) -> Result<PathBuf, ProviderError> {
        let folder = self.lock().cache_dir().join("incoming");
        fs::create_dir_all(&folder)
            .map_err(|e| ProviderError::BadResponse(format!("no place to put the result: {e}")))?;
        Ok(folder.join(Ulid::generate().to_string()))
    }

    pub(crate) async fn fetch_image(&self, request: &ImageRequest) -> Result<Done, ProviderError> {
        let file = self.incoming_file()?;
        let record = self.providers.image.run(request, &file).await;
        self.keep(file, record, MediaKind::Still, "picture")
    }

    pub(crate) async fn fetch_speech(
        &self,
        request: &SpeechRequest,
    ) -> Result<Done, ProviderError> {
        let file = self.incoming_file()?;
        let record = self.providers.speech.run(request, &file).await;
        self.keep(file, record, MediaKind::Audio, "recording")
    }

    pub(crate) async fn fetch_music(&self, request: &MusicRequest) -> Result<Done, ProviderError> {
        let file = self.incoming_file()?;
        let record = self.providers.music.run(request, &file).await;
        self.keep(file, record, MediaKind::Audio, "music track")
    }

    async fn fetch_transcript(&self, request: &TranscribeRequest) -> Result<Done, ProviderError> {
        let (cues, record) = self.providers.transcriber.run(request).await?;
        Ok(Done {
            result: json!({ "cues": cues }),
            record: Some(record),
        })
    }

    /// Checks what a provider wrote, and only then stores it in the project.
    /// A web page or a cut-off file under a picture's name never gets in.
    pub(crate) fn keep(
        &self,
        file: PathBuf,
        record: Result<topslate_providers::CallRecord, ProviderError>,
        expect: MediaKind,
        noun: &str,
    ) -> Result<Done, ProviderError> {
        let outcome = (|| {
            let record = record?;
            let bad = |why: String| {
                ProviderError::BadResponse(format!(
                    "the provider did not return a usable {noun}: {why}"
                ))
            };
            let probe = self.ffmpeg.probe(&file).map_err(|e| bad(e.to_string()))?;
            if probe.kind != expect {
                return Err(bad(format!("it is {:?}", probe.kind)));
            }
            let origin = AssetOrigin::Generated {
                provider: record.provider.clone(),
                model: record.model.clone(),
                prompt_version: record.prompt_version.clone(),
            };
            let mut store = self.lock();
            let hash = store
                .import_asset(&file, origin)
                .map_err(|e| ProviderError::BadResponse(format!("it could not be stored: {e}")))?;
            let _ = store.put_probe_json(&hash, &serde_json::to_string(&probe).unwrap_or_default());
            Ok(Done {
                result: json!({ "asset": hash.as_str() }),
                record: Some(record),
            })
        })();
        let _ = fs::remove_file(&file);
        outcome
    }
}

fn count(tally: &Mutex<Tally>, outcome: &Outcome) {
    let mut t = tally.lock().unwrap_or_else(|p| p.into_inner());
    if outcome.reused {
        t.reused += 1;
    } else {
        t.made += 1;
        t.spent += outcome.cost;
    }
}

/// The music laid end to end from the start to `total`, the last clip cut
/// short. It fades in at the start and out at the end.
fn music_track(asset: &AssetHash, length: Flicks, total: Flicks) -> Track {
    let mut clips = Vec::new();
    let mut at = Flicks::ZERO;
    while at < total {
        let duration = Flicks(length.0.min((total - at).0));
        clips.push(Clip {
            id: ClipId::new(format!("music-{}", clips.len() + 1)),
            asset: asset.clone(),
            start: at,
            duration,
            source_in: Flicks::ZERO,
            gain_millibel: 0,
            fade_in: Flicks::ZERO,
            fade_out: Flicks::ZERO,
        });
        at += duration;
    }
    let fade = |clip: &Clip| Flicks(MUSIC_FADE.0.min(clip.duration.0 / 2));
    if let Some(first) = clips.first_mut() {
        first.fade_in = fade(first);
    }
    if let Some(last) = clips.last_mut() {
        last.fade_out = fade(last);
    }
    Track {
        id: TrackId::new(MUSIC_TRACK),
        kind: TrackKind::Audio,
        clips,
    }
}
