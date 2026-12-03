//! Writing the finished videos.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use topslate_core::validate::validate_with;
use topslate_core::{AssetHash, Problem, ProblemKind, Severity};
use topslate_data::ExportPreset;
use topslate_export::{
    Cancel, ExportError, ExportReport, ExportRequest, FileAudio, FootageFrames, export,
};
use topslate_media::Ffmpeg;
use topslate_render::{CpuCompositor, PictureCache, RenderError, RenderInputs};
use topslate_store::{JobState, ProjectStore};

use crate::{Engine, PipelineError};

/// How much decoded picture memory renders may hold.
const PICTURE_BUDGET: usize = 512 * 1024 * 1024;

type Progress = Arc<dyn Fn(&str, u64, u64) + Send + Sync>;

impl Engine {
    /// Renders each preset in turn. Picks nothing up from a bad project: a
    /// missing picture or voice stops it before any work starts.
    pub async fn render(
        &self,
        presets: &[String],
        cancel: &Cancel,
    ) -> Result<Vec<ExportReport>, PipelineError> {
        self.render_with_progress(presets, cancel, Arc::new(|_, _, _| {}))
            .await
    }

    /// Like [`render`](Self::render), calling `progress` with the preset's
    /// name, frames done and frames in all.
    pub async fn render_with_progress(
        &self,
        presets: &[String],
        cancel: &Cancel,
        progress: Progress,
    ) -> Result<Vec<ExportReport>, PipelineError> {
        self.render_scoped(presets, cancel, progress, None, false)
            .await
    }

    /// Like [`render_with_progress`](Self::render_with_progress). With `copy`, a project made only
    /// of footage that already has the export's size, rate and codec has its picture copied from
    /// the video and not drawn again; each report says what happened and why.
    pub async fn render_with_copy(
        &self,
        presets: &[String],
        cancel: &Cancel,
        progress: Progress,
        copy: bool,
    ) -> Result<Vec<ExportReport>, PipelineError> {
        self.render_scoped(presets, cancel, progress, None, copy)
            .await
    }

    /// Renders the scene at `index` alone, in one preset, to the file `to`. The whole project must
    /// be ready to render, as for [`render`](Self::render). Loudness is set for the scene alone.
    /// Nothing is left beside `to` but the video, and a file already at `to` is never replaced.
    pub async fn render_scene_piece(
        &self,
        index: usize,
        preset: &str,
        to: &std::path::Path,
        cancel: &Cancel,
    ) -> Result<(), PipelineError> {
        if to.exists() {
            return Err(PipelineError::Data(format!(
                "{} is already there; it was not replaced.",
                to.display()
            )));
        }
        let parent = to.parent().unwrap_or_else(|| std::path::Path::new("."));
        let name = to
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let scratch = parent.join(format!(".{name}.work"));
        let _ = fs::remove_dir_all(&scratch);
        fs::create_dir_all(&scratch).map_err(|e| PipelineError::Data(e.to_string()))?;
        let scope = Scope {
            index,
            out_dir: scratch.clone(),
            base: "piece".to_string(),
        };
        let done = self
            .render_scoped(
                &[preset.to_string()],
                cancel,
                Arc::new(|_, _, _| {}),
                Some(scope),
                false,
            )
            .await
            .and_then(|reports| {
                let video = reports
                    .first()
                    .map(|r| r.video.clone())
                    .ok_or_else(|| PipelineError::Data("the scene made no video".to_string()))?;
                fs::rename(&video, to).map_err(|e| PipelineError::Data(e.to_string()))
            });
        let _ = fs::remove_dir_all(&scratch);
        done
    }

    async fn render_scoped(
        &self,
        presets: &[String],
        cancel: &Cancel,
        progress: Progress,
        scope: Option<Scope>,
        copy: bool,
    ) -> Result<Vec<ExportReport>, PipelineError> {
        self.sync_spec()?;
        let chosen: Vec<ExportPreset> = presets
            .iter()
            .map(|name| {
                self.data.preset(name).cloned().ok_or_else(|| {
                    PipelineError::Data(format!("there is no export preset called `{name}`"))
                })
            })
            .collect::<Result<_, _>>()?;

        let blocking: Vec<_> = self
            .problems()?
            .into_iter()
            .filter(|p| p.severity == Severity::Blocking)
            .collect();
        if !blocking.is_empty() {
            return Err(PipelineError::Blocked(blocking));
        }
        let (project, target_lufs, work_dir, out_dir, base, files, cues) = {
            let store = self.lock();
            let project = store.project().clone();
            // The same gathering the preview uses, so the two never read a project differently.
            let topslate_store::ProjectMedia { files, cues } = store.media(&project)?;
            let base = store
                .dir()
                .file_stem()
                .map_or_else(|| "video".to_string(), |s| s.to_string_lossy().into_owned());
            let work_dir = store.cache_dir().join("work");
            (
                project,
                store.spec().front.render.target_lufs,
                work_dir,
                store.renders_dir(),
                base,
                files,
                cues,
            )
        };
        let (project, out_dir, base) = match scope {
            Some(scope) => {
                let mut project = project;
                let scene = project
                    .sequence
                    .scenes
                    .get(scope.index)
                    .cloned()
                    .ok_or_else(|| {
                        PipelineError::Data(format!("there is no scene {}", scope.index + 1))
                    })?;
                project.sequence.scenes = vec![scene];
                project.sequence.markers.clear();
                (project, scope.out_dir, scope.base)
            }
            None => (project, out_dir, base),
        };
        // Hinglish captions: each word of the script in Roman letters, its timing kept, so the
        // burned-in captions and the caption files both follow.
        let cues = if self.hinglish_captions()? {
            let own = self.lock().dir().join("hinglish.toml");
            let fixed = match fs::read_to_string(&own) {
                Ok(text) => topslate_data::parse_spellings(&text)
                    .map_err(|e| PipelineError::Data(format!("`{}`: {e}", own.display())))?,
                Err(_) => std::collections::HashMap::new(),
            };
            cues.into_iter()
                .map(|(scene, words)| {
                    let words = words
                        .into_iter()
                        .map(|mut cue| {
                            cue.word = topslate_core::hinglish::romanize_word(
                                &cue.word,
                                &self.data.hinglish,
                                &fixed,
                            );
                            cue
                        })
                        .collect();
                    (scene, words)
                })
                .collect()
        } else {
            cues
        };
        fs::create_dir_all(&work_dir).map_err(|e| PipelineError::Data(e.to_string()))?;

        let largest = chosen
            .iter()
            .map(|p| p.width.max(p.height))
            .max()
            .unwrap_or(1920);
        let edge = largest + largest / 2;
        let loader_files = files.clone();
        let loader_ffmpeg = self.ffmpeg.clone();
        let cache = Arc::new(PictureCache::new(
            PICTURE_BUDGET,
            Box::new(move |hash: &AssetHash| {
                let path = loader_files.get(hash).ok_or_else(|| {
                    RenderError::PictureUnavailable(hash.clone(), "it is not in the project".into())
                })?;
                loader_ffmpeg
                    .decode_still(path, edge)
                    .map_err(|e| RenderError::PictureUnavailable(hash.clone(), e.to_string()))
            }),
        ));
        let footage_files = files.clone();
        let footage = Arc::new(FootageFrames::new(
            self.ffmpeg.clone(),
            Box::new(move |hash: &AssetHash| footage_files.get(hash).cloned()),
        ));
        let compositor = Arc::new(
            CpuCompositor::new(&self.data).map_err(|e| PipelineError::Data(e.to_string()))?,
        );

        let shared = Arc::new(Shared {
            project,
            cues,
            files,
            cache,
            footage,
            compositor,
            levels: self.data.audio.clone(),
            max_caption_chars: self.data.captions.max_chars,
            max_draw_threads: self.data.render.max_draw_threads,
            target_lufs,
            out_dir,
            segment_dir: work_dir.with_file_name("segments"),
            work_dir,
            base,
            cancel: cancel.clone(),
            progress,
            copy,
        });

        let mut reports = Vec::new();
        for preset in chosen {
            // Each shape of frame has its own windows over the clips that are wider than it.
            let drawn = Arc::new(self.reframed(&shared.project, (preset.width, preset.height))?);
            let (shared, ffmpeg) = (shared.clone(), self.ffmpeg.clone());
            let report =
                tokio::task::spawn_blocking(move || run_export(&ffmpeg, &shared, &drawn, &preset))
                    .await
                    .map_err(|e| {
                        PipelineError::Job(format!("the export stopped unexpectedly: {e}"))
                    })?;
            reports.push(match report {
                Ok(report) => report,
                Err(ExportError::Cancelled) => return Err(PipelineError::Cancelled),
                Err(ExportError::Blocked(problems)) => {
                    return Err(PipelineError::Blocked(problems));
                }
                Err(e) => return Err(e.into()),
            });
        }
        Ok(reports)
    }
}

/// One scene, drawn alone and written under another name.
struct Scope {
    index: usize,
    out_dir: PathBuf,
    base: String,
}

struct Shared {
    project: topslate_core::Project,
    cues: BTreeMap<topslate_core::SceneId, Vec<topslate_core::WordCue>>,
    files: HashMap<AssetHash, PathBuf>,
    cache: Arc<PictureCache>,
    footage: Arc<FootageFrames>,
    compositor: Arc<CpuCompositor>,
    levels: topslate_data::AudioLevels,
    max_caption_chars: usize,
    max_draw_threads: usize,
    target_lufs: i8,
    out_dir: PathBuf,
    work_dir: PathBuf,
    segment_dir: PathBuf,
    base: String,
    cancel: Cancel,
    progress: Progress,
    copy: bool,
}

fn run_export(
    ffmpeg: &Ffmpeg,
    shared: &Shared,
    project: &topslate_core::Project,
    preset: &ExportPreset,
) -> Result<ExportReport, ExportError> {
    let files = shared.files.clone();
    let audio = FileAudio::new(ffmpeg.clone(), move |hash: &AssetHash| {
        files.get(hash).cloned()
    });
    let name = preset.name.clone();
    let progress = |done: u64, total: u64| (shared.progress)(&name, done, total);
    let files = shared.files.clone();
    let copy_from = move |hash: &AssetHash| files.get(hash).cloned();
    export(
        ffmpeg,
        &ExportRequest {
            inputs: RenderInputs {
                project,
                cues: &shared.cues,
                pictures: &*shared.cache,
                footage: &*shared.footage,
            },
            compositor: &*shared.compositor,
            audio: &audio,
            levels: &shared.levels,
            preset,
            target_lufs: shared.target_lufs,
            max_caption_chars: shared.max_caption_chars,
            max_draw_threads: shared.max_draw_threads,
            out_dir: &shared.out_dir,
            base_name: &shared.base,
            work_dir: &shared.work_dir,
            segment_dir: &shared.segment_dir,
            cancel: &shared.cancel,
            progress: &progress,
            copy_from: if shared.copy { Some(&copy_from) } else { None },
        },
    )
}

/// A scene may run this long after its voice ends before it is reported.
const LONG_SILENCE_MS: i64 = 3_000;

impl Engine {
    /// Everything wrong with the project as it stands: what the model alone shows, and
    /// what only the files and the job records show. `render` refuses on the blocking
    /// ones; `status` lists them all.
    pub(crate) fn problems(&self) -> Result<Vec<Problem>, PipelineError> {
        let project = self.lock().project().clone();
        let mut problems = validate_with(&project, &self.data.captions.reading);
        problems.extend(stale_voices(&self.lock(), &project)?);
        problems.extend(undrawable_text(&project));

        let one_frame = topslate_core::Flicks::from_frames(1, project.fps);
        let missing = |what: &str, scene: Option<&topslate_core::Scene>| Problem {
            severity: Severity::Blocking,
            kind: ProblemKind::MissingFile,
            scene: scene.map(|s| s.id.clone()),
            message: match scene {
                Some(s) => format!(
                    "The {what} file for \"{}\" is missing from the project; make it again.",
                    s.title
                ),
                None => format!("The {what} file is missing from the project; make it again."),
            },
        };
        for scene in &project.sequence.scenes {
            if let Some(picture) = &scene.picture
                && self.lock().asset_path(picture).is_none()
            {
                problems.push(missing("picture", Some(scene)));
            }
            if let Some(footage) = &scene.footage
                && self.lock().asset_path(&footage.asset).is_none()
            {
                problems.push(missing("video", Some(scene)));
            }
            let Some(voice) = &scene.voice else { continue };
            if self.lock().asset_path(voice).is_none() {
                problems.push(missing("voice", Some(scene)));
                continue;
            }
            let Some(length) = self.probe_asset(voice)?.duration else {
                continue;
            };
            if length > scene.duration + one_frame {
                problems.push(Problem {
                    severity: Severity::Blocking,
                    kind: ProblemKind::VoiceLongerThanScene,
                    scene: Some(scene.id.clone()),
                    message: format!(
                        "The voice for \"{}\" is {:.1} s, longer than the scene ({:.1} s); it would be cut off. Lengthen the scene or shorten the narration.",
                        scene.title,
                        length.to_millis() as f64 / 1000.0,
                        scene.duration.to_millis() as f64 / 1000.0
                    ),
                });
            } else if (scene.duration - length).to_millis() > LONG_SILENCE_MS {
                problems.push(Problem {
                    severity: Severity::Warning,
                    kind: ProblemKind::LongSilence,
                    scene: Some(scene.id.clone()),
                    message: format!(
                        "\"{}\" has {:.1} s of silence after its voice ends.",
                        scene.title,
                        (scene.duration - length).to_millis() as f64 / 1000.0
                    ),
                });
            }
        }
        for track in &project.sequence.tracks {
            for clip in &track.clips {
                if self.lock().asset_path(&clip.asset).is_none() {
                    problems.push(missing(track.id.as_str(), None));
                }
            }
        }
        Ok(problems)
    }
}

/// Scenes whose voice was recorded from words other than the narration they have now.
/// A voice that no job here made (one brought in by hand) cannot be judged and is left alone.
fn stale_voices(
    store: &ProjectStore,
    project: &topslate_core::Project,
) -> Result<Vec<Problem>, PipelineError> {
    let jobs: Vec<_> = store
        .jobs()?
        .into_iter()
        .filter(|j| j.kind == "speech" && j.state == JobState::Succeeded)
        .collect();
    let mut stale = Vec::new();
    for scene in &project.sequence.scenes {
        let Some(voice) = &scene.voice else { continue };
        let spoken: Vec<String> = jobs
            .iter()
            .filter(|job| {
                job.result_json
                    .as_deref()
                    .and_then(|text| serde_json::from_str::<serde_json::Value>(text).ok())
                    .is_some_and(|result| result["asset"].as_str() == Some(voice.as_str()))
            })
            .filter_map(|job| serde_json::from_str::<serde_json::Value>(&job.request_json).ok())
            .filter_map(|request| request["text"].as_str().map(str::to_string))
            .collect();
        if !spoken.is_empty() && !spoken.contains(&scene.narration) {
            stale.push(Problem {
                severity: Severity::Blocking,
                kind: ProblemKind::StaleVoice,
                scene: Some(scene.id.clone()),
                message: format!(
                    "The narration changed after the voice for \"{}\" was made; make the voices again.",
                    scene.title
                ),
            });
        }
    }
    Ok(stale)
}

/// Scenes whose narration or callout has characters no bundled font can draw. Such
/// characters would simply be missing from the captions, so the video is not made.
fn undrawable_text(project: &topslate_core::Project) -> Vec<Problem> {
    let fonts = topslate_render::Fonts::bundled();
    let mut problems = Vec::new();
    for scene in &project.sequence.scenes {
        let text = format!(
            "{} {}",
            scene.narration,
            scene.callout.as_deref().unwrap_or("")
        );
        let missing = topslate_render::uncovered_characters(&text, &fonts);
        if !missing.is_empty() {
            let shown: String = missing.iter().take(12).collect();
            problems.push(Problem {
                severity: Severity::Blocking,
                kind: ProblemKind::UndrawableText,
                scene: Some(scene.id.clone()),
                message: format!(
                    "\"{}\" has characters no bundled font can draw ({shown}{}); they would be missing from the captions.",
                    scene.title,
                    if missing.len() > 12 { " and more" } else { "" }
                ),
            });
        }
    }
    problems
}
