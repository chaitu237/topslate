//! From spec to finished videos, with stand-in providers.

use std::path::PathBuf;
use std::sync::Arc;

use topslate_core::{
    Command, Flicks, Fps, MAX_SCENE_DURATION, Micros, SceneId, Severity, validate,
};
use topslate_export::Cancel;
use topslate_jobs::{Caps, MemoryLedger, TokioPause};
use topslate_media::Ffmpeg;
use topslate_pipeline::{Engine, Options, PipelineError, RunnerParts};
use topslate_providers::{ProviderError, Providers, fake};
use topslate_secrets::Redactor;
use topslate_spec::VideoSpec;
use topslate_store::{JobState, ProjectStore, TranscriptSource};

const PROTO: &str = include_str!("../../topslate-spec/tests/fixtures/prototype.video.spec.md");
const DRAFTS: [&str; 2] = ["draft-360", "draft-360-vertical"];

fn ffmpeg() -> Ffmpeg {
    Ffmpeg::locate().unwrap_or_else(|e| panic!("{e}. Build it with: bash tools/ffmpeg/build.sh"))
}

fn parts(caps: Caps) -> RunnerParts {
    RunnerParts {
        caps,
        ledger: Arc::new(MemoryLedger::default()),
        pause: Arc::new(TokioPause),
        redactor: Redactor::default(),
    }
}

struct Project {
    _tmp: tempfile::TempDir,
    dir: PathBuf,
}

fn new_project(edit: impl FnOnce(&mut VideoSpec)) -> Project {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("batteries.topslate");
    let mut spec = VideoSpec::parse(PROTO).unwrap();
    edit(&mut spec);
    drop(ProjectStore::create(&dir, &spec).unwrap());
    Project { _tmp: tmp, dir }
}

fn engine(p: &Project, providers: Providers, caps: Caps) -> Engine {
    Engine::open(
        &p.dir,
        providers,
        ffmpeg(),
        topslate_data::load().unwrap(),
        parts(caps),
    )
    .unwrap()
}

fn store(p: &Project) -> ProjectStore {
    ProjectStore::open(&p.dir).unwrap()
}

#[tokio::test]
async fn a_spec_becomes_a_project_with_pictures_voices_music_and_fitted_scenes() {
    let p = new_project(|_| {});
    let digest_before = store(&p).spec().script_digest();
    let opening = store(&p).project().clone();
    let e = engine(&p, fake::providers(&ffmpeg()), Caps::default());
    let report = e.generate(&Options::default()).await.unwrap();
    assert!(report.failed.is_empty(), "{:?}", report.failed);
    // 4 pictures, 4 voices, 4 transcripts, 1 music.
    assert_eq!((report.made, report.reused), (13, 0));

    let s = store(&p);
    let project = s.project();
    let fps = Fps::F24;
    for scene in &project.sequence.scenes {
        assert!(
            scene.picture.is_some() && scene.voice.is_some(),
            "{}",
            scene.id
        );
        let voice = s.asset_path(scene.voice.as_ref().unwrap()).unwrap();
        let length = ffmpeg().probe(&voice).unwrap().duration.unwrap();
        let wanted = length + Flicks::from_millis(300);
        let frame = Flicks::from_frames(1, fps);
        let rounded = Flicks((wanted.0 + frame.0 - 1) / frame.0 * frame.0);
        assert_eq!(scene.duration, rounded, "{}", scene.id);
        let (_, source) = s
            .transcript(scene.voice.as_ref().unwrap())
            .unwrap()
            .unwrap();
        assert_eq!(source, TranscriptSource::Transcribed);
    }
    let music: Vec<_> = project
        .sequence
        .tracks
        .iter()
        .filter(|t| t.id.as_str() == "music")
        .collect();
    assert_eq!(music.len(), 1);
    let clips = &music[0].clips;
    assert_eq!(clips[0].start, Flicks::ZERO);
    for pair in clips.windows(2) {
        assert_eq!(pair[0].start + pair[0].duration, pair[1].start, "no gap");
    }
    let last = clips.last().unwrap();
    assert_eq!(
        last.start + last.duration,
        project.sequence.total_duration()
    );
    assert!(
        validate(project)
            .iter()
            .all(|x| x.severity != Severity::Blocking)
    );
    assert_eq!(
        s.spec().script_digest(),
        digest_before,
        "approval is not reopened"
    );
    assert_eq!(report.caption_source.len(), 4);

    // Every change can be undone back to the opening state.
    let mut s = s;
    while s.can_undo() {
        s.undo().unwrap();
    }
    assert_eq!(s.project(), &opening);
}

#[tokio::test]
async fn the_estimate_matches_what_is_then_spent_and_drops_to_zero_afterwards() {
    let p = new_project(|_| {});
    let file = topslate_data::load().unwrap().gemini;
    let e = engine(&p, fake::priced(&ffmpeg(), &file), Caps::default());
    let estimate = e.estimate(&Options::default()).unwrap();
    // Four 2K pictures at $0.0504 each, plus voices, timings and one track.
    assert!(
        estimate.total > Micros(4 * 50_400 + 80_000),
        "{}",
        estimate.total
    );
    let counts: Vec<(String, u32)> = estimate
        .lines
        .iter()
        .map(|l| (l.kind.as_str().to_string(), l.count))
        .collect();
    assert_eq!(
        counts,
        [
            ("image".into(), 4),
            ("speech".into(), 4),
            ("transcribe".into(), 4),
            ("music".into(), 1)
        ]
    );
    let report = e.generate(&Options::default()).await.unwrap();
    assert_eq!(report.spent, estimate.total);
    assert_eq!(e.estimate(&Options::default()).unwrap().total, Micros::ZERO);
}

#[tokio::test]
async fn running_twice_makes_nothing_new() {
    let p = new_project(|_| {});
    let e = engine(&p, fake::providers(&ffmpeg()), Caps::default());
    let first = e.generate(&Options::default()).await.unwrap();
    let revision = store(&p).revision();
    let second = e.generate(&Options::default()).await.unwrap();
    assert_eq!(
        (second.made, second.reused, second.spent),
        (0, first.made, Micros::ZERO)
    );
    assert_eq!(store(&p).revision(), revision);
}

#[tokio::test]
async fn changing_one_narration_remakes_only_that_scene() {
    let p = new_project(|_| {});
    let e = engine(&p, fake::providers(&ffmpeg()), Caps::default());
    e.generate(&Options::default()).await.unwrap();
    let total_before = store(&p).project().sequence.total_duration();
    {
        let mut s = store(&p);
        let r = s.revision();
        s.apply(
            Command::SetNarration {
                scene: SceneId::new("scene_02"),
                narration: "Shorter words now.".into(),
            },
            r,
        )
        .unwrap();
    }
    let e = engine(&p, fake::providers(&ffmpeg()), Caps::default());
    let report = e.generate(&Options::default()).await.unwrap();
    assert_eq!(report.made, 3, "picture, voice and timings of scene 2");
    let s = store(&p);
    let total = s.project().sequence.total_duration();
    assert!(total < total_before);
    let music = s
        .project()
        .sequence
        .tracks
        .iter()
        .find(|t| t.id.as_str() == "music")
        .unwrap();
    let last = music.clips.last().unwrap();
    assert_eq!(
        last.start + last.duration,
        total,
        "music is laid again to the new length"
    );
}

#[tokio::test]
async fn a_provider_that_returns_a_web_page_instead_of_a_picture_fails_that_scene_only() {
    let p = new_project(|_| {});
    let script = fake::Script::default().image_garbage_when("Lithium Dendrite");
    let e = engine(&p, fake::scripted(&ffmpeg(), None, script), Caps::default());
    let report = e.generate(&Options::default()).await.unwrap();
    assert_eq!(report.failed.len(), 1, "{:?}", report.failed);
    assert_eq!(report.failed[0].0, SceneId::new("scene_02"));
    assert!(
        report.failed[0].1.contains("picture"),
        "{}",
        report.failed[0].1
    );
    let s = store(&p);
    let scenes = &s.project().sequence.scenes;
    assert!(scenes[1].picture.is_none());
    assert!(
        scenes[1].voice.is_some(),
        "the scene's other work still finishes"
    );
    assert!(scenes[0].picture.is_some() && scenes[3].picture.is_some());
}

#[tokio::test]
async fn a_scene_with_no_narration_keeps_its_target_length_and_gets_no_voice() {
    let p = new_project(|spec| spec.front.scenes[2].narration = String::new());
    let e = engine(&p, fake::providers(&ffmpeg()), Caps::default());
    let report = e.generate(&Options::default()).await.unwrap();
    assert!(report.failed.is_empty(), "{:?}", report.failed);
    let s = store(&p);
    let scene = &s.project().sequence.scenes[2];
    assert!(scene.voice.is_none());
    assert_eq!(scene.duration, Flicks::from_millis(6_000));
    assert_eq!(report.caption_source.len(), 3);
}

#[tokio::test]
async fn a_voice_longer_than_the_maximum_scene_is_clamped_and_reported() {
    let long = "word ".repeat(1_600);
    let p = new_project(|spec| spec.front.scenes[0].narration = long.trim().to_string());
    let e = engine(&p, fake::providers(&ffmpeg()), Caps::default());
    let report = e
        .generate(&Options {
            music: false,
            transcribe: false,
            ..Options::default()
        })
        .await
        .unwrap();
    assert_eq!(report.clamped, vec![SceneId::new("scene_01")]);
    assert_eq!(
        store(&p).project().sequence.scenes[0].duration,
        MAX_SCENE_DURATION
    );
}

#[tokio::test]
async fn when_transcription_is_unavailable_captions_fall_back_to_the_estimate() {
    let p = new_project(|_| {});
    let mut script = fake::Script::default();
    for _ in 0..4 {
        script = script.transcribe_fails(ProviderError::Unsupported("not here".into()));
    }
    let e = engine(&p, fake::scripted(&ffmpeg(), None, script), Caps::default());
    let report = e.generate(&Options::default()).await.unwrap();
    assert!(report.failed.is_empty(), "{:?}", report.failed);
    assert!(
        report
            .caption_source
            .iter()
            .all(|(_, s)| *s == TranscriptSource::Estimated)
    );
    let renders = e
        .render(&DRAFTS.map(String::from), &Cancel::new())
        .await
        .unwrap();
    assert!(renders.iter().all(|r| r.passed()));
    let srt = std::fs::read_to_string(&renders[0].srt).unwrap();
    assert!(srt.contains("Inside a sub-zero"), "{srt}");
}

#[tokio::test]
async fn crossing_the_cap_stops_before_anything_is_spent() {
    let p = new_project(|_| {});
    let file = topslate_data::load().unwrap().gemini;
    let caps = Caps {
        project: Micros(10_000),
        day: Micros(5_000_000),
    };
    let e = engine(&p, fake::priced(&ffmpeg(), &file), caps);
    match e.generate(&Options::default()).await {
        Err(PipelineError::NeedsApproval { which, cap, .. }) => {
            assert_eq!((which, cap), ("project", Micros(10_000)))
        }
        other => panic!("{other:?}"),
    }
    let jobs = store(&p).jobs().unwrap();
    assert!(
        jobs.iter().all(|j| j.state != JobState::Succeeded),
        "{jobs:?}"
    );
    assert_eq!(store(&p).committed_spend().unwrap(), Micros::ZERO);

    e.approve_extra(Micros(1_000_000));
    e.generate(&Options::default()).await.unwrap();
}

#[tokio::test]
async fn render_writes_both_shapes_with_caption_files_and_passing_checks() {
    let p = new_project(|_| {});
    let e = engine(&p, fake::providers(&ffmpeg()), Caps::default());
    e.generate(&Options::default()).await.unwrap();
    let renders = e
        .render(&DRAFTS.map(String::from), &Cancel::new())
        .await
        .unwrap();
    assert_eq!(renders.len(), 2);
    for report in &renders {
        assert!(report.passed(), "{:#?}", report.checks);
        assert!(report.video.starts_with(p.dir.join("renders")));
        assert!(report.srt.is_file() && report.vtt.is_file());
    }
    let srt = std::fs::read_to_string(&renders[0].srt).unwrap();
    let entries = srt.split("\n\n").filter(|e| !e.trim().is_empty()).count();
    assert!(entries >= 8, "{entries} caption entries");
    let status = e.status().unwrap();
    assert_eq!(status.renders.len(), 2);
    assert_eq!(status.scenes, 4);
    assert!(
        status.uncovered_characters.is_empty(),
        "{:?}",
        status.uncovered_characters
    );
}

#[tokio::test]
async fn render_refuses_a_project_with_a_missing_picture() {
    let p = new_project(|_| {});
    let e = engine(&p, fake::providers(&ffmpeg()), Caps::default());
    let result = e.render(&DRAFTS.map(String::from), &Cancel::new()).await;
    assert!(
        matches!(result, Err(PipelineError::Blocked(_))),
        "{result:?}"
    );
    let unknown = e
        .render(&["no-such-preset".to_string()], &Cancel::new())
        .await;
    assert!(
        matches!(unknown, Err(PipelineError::Data(_))),
        "{unknown:?}"
    );
}

#[tokio::test]
async fn a_hand_edit_to_the_spec_file_is_applied_before_work_and_a_broken_one_stops_it() {
    use topslate_pipeline::SpecSync;
    let p = new_project(|_| {});
    let e = engine(&p, fake::providers(&ffmpeg()), Caps::default());
    assert_eq!(e.sync_spec().unwrap(), SpecSync::InSync);
    assert_eq!(e.status().unwrap().spec, "in_sync");

    let file = p.dir.join("video.spec.md");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(
        &file,
        text.replace(
            "Conventional liquid electrolytes",
            "Plain old liquid electrolytes",
        ),
    )
    .unwrap();
    assert_eq!(e.status().unwrap().spec, "changed_on_disk");
    assert_eq!(e.sync_spec().unwrap(), SpecSync::Applied);
    assert!(
        store(&p).project().sequence.scenes[1]
            .narration
            .starts_with("Plain old")
    );
    assert_eq!(e.sync_spec().unwrap(), SpecSync::InSync, "applied once");
    // One undo takes the hand edit back.
    let mut s = store(&p);
    assert!(s.undo().unwrap());
    assert!(
        s.project().sequence.scenes[1]
            .narration
            .starts_with("Conventional")
    );
    drop(s);

    // Generation starts from what the file says.
    let again = engine(&p, fake::providers(&ffmpeg()), Caps::default());
    std::fs::write(
        &file,
        text.replace(
            "Conventional liquid electrolytes",
            "Edited again, liquid electrolytes",
        ),
    )
    .unwrap();
    again
        .generate(&Options {
            music: false,
            transcribe: false,
            ..Options::default()
        })
        .await
        .unwrap();
    assert!(
        store(&p).project().sequence.scenes[1]
            .narration
            .starts_with("Edited again")
    );

    // A file that no longer parses stops the work and changes nothing.
    let revision = store(&p).revision();
    std::fs::write(&file, "---\nnot: [valid\n---\n").unwrap();
    assert_eq!(
        again.status().unwrap().spec.split(':').next(),
        Some("invalid")
    );
    match again.generate(&Options::default()).await {
        Err(PipelineError::SpecInvalid(reason)) => assert!(!reason.is_empty()),
        other => panic!("{other:?}"),
    }
    assert_eq!(store(&p).revision(), revision);
    assert!(
        store(&p).jobs().unwrap().is_empty()
            || store(&p)
                .jobs()
                .unwrap()
                .iter()
                .all(|j| j.state == JobState::Succeeded)
    );
}

#[tokio::test]
async fn render_refuses_a_scene_whose_narration_changed_after_its_voice_was_made() {
    let p = new_project(|_| {});
    let e = engine(&p, fake::providers(&ffmpeg()), Caps::default());
    e.generate(&Options::default()).await.unwrap();
    {
        let mut s = store(&p);
        let r = s.revision();
        s.apply(
            Command::SetNarration {
                scene: SceneId::new("scene_02"),
                narration: "Words nobody has recorded yet.".into(),
            },
            r,
        )
        .unwrap();
    }
    // A fresh engine, as a new run of the program would be: the old voice is still attached.
    let e = engine(&p, fake::providers(&ffmpeg()), Caps::default());
    match e.render(&DRAFTS.map(String::from), &Cancel::new()).await {
        Err(PipelineError::Blocked(problems)) => {
            assert!(
                problems
                    .iter()
                    .any(|p| p.scene == Some(SceneId::new("scene_02"))
                        && p.message.contains("narration changed")),
                "{problems:?}"
            );
        }
        other => panic!("rendered with the old voice: {:?}", other.map(|r| r.len())),
    }

    // Making the voices again clears it, and unchanged scenes were not touched.
    let report = e.generate(&Options::default()).await.unwrap();
    assert_eq!(report.made, 3);
    let reports = e
        .render(&DRAFTS.map(String::from), &Cancel::new())
        .await
        .unwrap();
    assert!(reports.iter().all(|r| r.passed()));
}

#[tokio::test]
async fn the_estimate_sees_a_script_edited_by_hand_before_anything_is_spent() {
    let p = new_project(|_| {});
    let prices = topslate_data::load().unwrap().gemini;
    let e = engine(&p, fake::priced(&ffmpeg(), &prices), Caps::default());
    e.generate(&Options::default()).await.unwrap();
    assert_eq!(e.estimate(&Options::default()).unwrap().total, Micros::ZERO);

    // The person edits the spec file in a text editor; nothing has accepted the change yet.
    let file = p.dir.join("video.spec.md");
    let text = std::fs::read_to_string(&file)
        .unwrap()
        .replace("Inside a sub-zero dry-room lab", "Inside a freezing lab");
    std::fs::write(&file, text).unwrap();

    let e = engine(&p, fake::priced(&ffmpeg(), &prices), Caps::default());
    let estimate = e.estimate(&Options::default()).unwrap();
    assert!(
        estimate.total > Micros::ZERO,
        "the estimate said nothing would be spent, but the new words need a picture and a voice"
    );
    let report = e.generate(&Options::default()).await.unwrap();
    assert_eq!(
        report.spent, estimate.total,
        "what is spent equals what was shown"
    );
}

/// Hears everything the stand-in says, but writes one word down differently.
struct Mishearing {
    inner: std::sync::Arc<dyn topslate_providers::Transcriber>,
    from: &'static str,
    to: &'static str,
}

#[async_trait::async_trait]
impl topslate_providers::Transcriber for Mishearing {
    fn estimate(
        &self,
        request: &topslate_providers::TranscribeRequest,
    ) -> topslate_providers::Estimate {
        self.inner.estimate(request)
    }
    async fn run(
        &self,
        request: &topslate_providers::TranscribeRequest,
    ) -> Result<(Vec<topslate_core::WordCue>, topslate_providers::CallRecord), ProviderError> {
        let (mut cues, record) = self.inner.run(request).await?;
        if self.to.is_empty() {
            cues.retain(|cue| cue.word != self.from);
        } else {
            for cue in &mut cues {
                if cue.word == self.from {
                    cue.word = self.to.to_string();
                }
            }
        }
        Ok((cues, record))
    }
}

#[tokio::test]
async fn captions_show_the_script_and_a_misheard_word_is_reported() {
    let p = new_project(|_| {});
    let mut providers = fake::providers(&ffmpeg());
    providers.transcriber = std::sync::Arc::new(Mishearing {
        inner: providers.transcriber.clone(),
        from: "lab,",
        to: "lap,",
    });
    let e = engine(&p, providers, Caps::default());
    let report = e.generate(&Options::default()).await.unwrap();
    assert!(report.failed.is_empty(), "{:?}", report.failed);

    // The scene that says "lab": its caption shows "lab", and the report says what was heard.
    let flagged: Vec<_> = report
        .voice_checks
        .iter()
        .flat_map(|(scene, found)| found.iter().map(move |m| (scene.clone(), m.clone())))
        .collect();
    assert_eq!(flagged.len(), 1, "{flagged:?}");
    assert!(matches!(
        &flagged[0].1,
        topslate_core::Mismatch::Changed { script, heard, .. } if script == "lab" && heard == "lap"
    ));
    let s = store(&p);
    let scene = s
        .project()
        .sequence
        .scenes
        .iter()
        .find(|sc| sc.id == flagged[0].0)
        .unwrap();
    let (cues, source) = s
        .transcript(scene.voice.as_ref().unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(source, TranscriptSource::Transcribed);
    assert!(
        cues.iter()
            .any(|c| c.word.trim_matches(|ch: char| !ch.is_alphanumeric()) == "lab")
    );
    assert!(cues.iter().all(|c| !c.word.contains("lap")));

    // Running again changes nothing and reports the same single difference.
    let again = e.generate(&Options::default()).await.unwrap();
    assert_eq!(
        again
            .voice_checks
            .iter()
            .map(|(_, m)| m.len())
            .sum::<usize>(),
        1
    );
}

#[tokio::test]
async fn changing_a_camera_move_makes_nothing_new() {
    let p = new_project(|_| {});
    let prices = topslate_data::load().unwrap().gemini;
    let e = engine(&p, fake::priced(&ffmpeg(), &prices), Caps::default());
    e.generate(&Options::default()).await.unwrap();
    {
        let mut s = store(&p);
        let r = s.revision();
        s.apply(
            Command::SetCamera {
                scene: SceneId::new("scene_02"),
                camera_rig: "low_angle_24mm".into(),
            },
            r,
        )
        .unwrap();
    }
    // The move is drawn by the renderer from the same picture, so nothing is bought again.
    let e = engine(&p, fake::priced(&ffmpeg(), &prices), Caps::default());
    assert_eq!(e.estimate(&Options::default()).unwrap().total, Micros::ZERO);
    let report = e.generate(&Options::default()).await.unwrap();
    assert_eq!((report.made, report.spent), (0, Micros::ZERO));
}

#[tokio::test]
async fn render_refuses_text_no_bundled_font_can_draw() {
    // Emoji has no bundled font (A7 bundled Tamil and the other 7 Indian scripts; Question #8
    // keeps refusing uncovered emoji rather than bundling an emoji font).
    let p = new_project(|spec| spec.front.scenes[1].narration = "Fast 🔋 charge".to_string());
    let e = engine(&p, fake::providers(&ffmpeg()), Caps::default());
    e.generate(&Options::default()).await.unwrap();
    match e.render(&DRAFTS.map(String::from), &Cancel::new()).await {
        Err(PipelineError::Blocked(problems)) => {
            let found = problems
                .iter()
                .find(|p| p.scene == Some(SceneId::new("scene_02")))
                .unwrap_or_else(|| panic!("{problems:?}"));
            assert!(
                found.message.contains('🔋') && found.message.contains("font"),
                "{}",
                found.message
            );
            assert_eq!(
                problems.len(),
                1,
                "only the scene with the undrawable text: {problems:?}"
            );
        }
        other => panic!(
            "rendered with letters missing: {:?}",
            other.map(|r| r.len())
        ),
    }
}

fn set_duration(p: &Project, scene: &str, ms: i64) {
    let mut s = store(p);
    let r = s.revision();
    s.apply(
        Command::SetSceneDuration {
            scene: SceneId::new(scene),
            duration: Flicks::from_millis(ms),
        },
        r,
    )
    .unwrap();
}

#[tokio::test]
async fn render_refuses_a_scene_shorter_than_its_voice() {
    let p = new_project(|_| {});
    let e = engine(&p, fake::providers(&ffmpeg()), Caps::default());
    e.generate(&Options::default()).await.unwrap();
    set_duration(&p, "scene_02", 1_500);
    let e = engine(&p, fake::providers(&ffmpeg()), Caps::default());
    match e.render(&DRAFTS.map(String::from), &Cancel::new()).await {
        Err(PipelineError::Blocked(problems)) => assert!(
            problems
                .iter()
                .any(|p| p.scene == Some(SceneId::new("scene_02"))
                    && p.message.contains("voice")
                    && p.message.contains("longer")),
            "{problems:?}"
        ),
        other => panic!(
            "rendered with the voice cut off: {:?}",
            other.map(|r| r.len())
        ),
    }
}

#[tokio::test]
async fn long_silence_after_a_voice_is_a_warning_and_does_not_stop_the_render() {
    let p = new_project(|_| {});
    let e = engine(&p, fake::providers(&ffmpeg()), Caps::default());
    e.generate(&Options::default()).await.unwrap();
    let before = e.status().unwrap().problems.len();
    let current = store(&p).project().sequence.scenes[1].duration.to_millis();
    set_duration(&p, "scene_02", current + 5_000);
    let e = engine(&p, fake::providers(&ffmpeg()), Caps::default());
    let problems = e.status().unwrap().problems;
    let silence: Vec<_> = problems
        .iter()
        .filter(|p| p.scene == Some(SceneId::new("scene_02")) && p.message.contains("silence"))
        .collect();
    assert_eq!(silence.len(), 1, "{problems:?}");
    assert_eq!(silence[0].severity, Severity::Warning);
    assert_eq!(
        problems.len(),
        before + 1,
        "nothing else is reported: {problems:?}"
    );
    e.render(&DRAFTS.map(String::from), &Cancel::new())
        .await
        .expect("a warning does not stop the render");
}

#[tokio::test]
async fn render_refuses_when_a_voice_or_music_file_is_gone() {
    let p = new_project(|_| {});
    let e = engine(&p, fake::providers(&ffmpeg()), Caps::default());
    e.generate(&Options::default()).await.unwrap();
    let (voice, music) = {
        let s = store(&p);
        let project = s.project();
        let voice = s
            .asset_path(project.sequence.scenes[2].voice.as_ref().unwrap())
            .unwrap();
        let music = s
            .asset_path(&project.sequence.tracks[0].clips[0].asset)
            .unwrap();
        (voice, music)
    };
    std::fs::remove_file(voice).unwrap();
    std::fs::remove_file(music).unwrap();
    let e = engine(&p, fake::providers(&ffmpeg()), Caps::default());
    match e.render(&DRAFTS.map(String::from), &Cancel::new()).await {
        Err(PipelineError::Blocked(problems)) => {
            let missing: Vec<_> = problems
                .iter()
                .filter(|p| p.message.contains("missing"))
                .collect();
            assert_eq!(missing.len(), 2, "{problems:?}");
            assert!(
                missing
                    .iter()
                    .any(|p| p.scene == Some(SceneId::new("scene_03")))
            );
            assert!(
                missing
                    .iter()
                    .any(|p| p.scene.is_none() && p.message.contains("music"))
            );
        }
        other => panic!("{:?}", other.map(|r| r.len())),
    }
}

#[tokio::test]
async fn a_strict_voice_check_fails_a_scene_whose_number_was_said_wrongly() {
    let mishearing = |p: &Project| {
        let mut providers = fake::providers(&ffmpeg());
        providers.transcriber = std::sync::Arc::new(Mishearing {
            inner: providers.transcriber.clone(),
            from: "450",
            to: "540",
        });
        engine(p, providers, Caps::default())
    };

    // By default a difference is reported and the run still succeeds.
    let p = new_project(|_| {});
    let report = mishearing(&p).generate(&Options::default()).await.unwrap();
    assert!(report.failed.is_empty(), "{:?}", report.failed);
    assert_eq!(report.voice_checks.len(), 1);

    // Asked to be strict, the same difference fails that scene and says what was heard.
    let p = new_project(|_| {});
    let strict = Options {
        voice_check: topslate_pipeline::VoiceCheck::Block,
        ..Options::default()
    };
    let report = mishearing(&p).generate(&strict).await.unwrap();
    assert_eq!(report.failed.len(), 1, "{:?}", report.failed);
    let (scene, reason) = &report.failed[0];
    assert_eq!(scene, &SceneId::new("scene_01"));
    assert!(reason.contains("450") && reason.contains("540"), "{reason}");

    // A word never heard at all also fails the scene when strict.
    let p = new_project(|_| {});
    let mut providers = fake::providers(&ffmpeg());
    providers.transcriber = std::sync::Arc::new(Mishearing {
        inner: providers.transcriber.clone(),
        from: "lab,",
        to: "",
    });
    let report = engine(&p, providers, Caps::default())
        .generate(&strict)
        .await
        .unwrap();
    assert_eq!(report.failed.len(), 1, "{:?}", report.failed);
    let (scene, reason) = &report.failed[0];
    assert_eq!(scene, &SceneId::new("scene_01"));
    assert!(reason.contains("lab"), "{reason}");

    // A small spelling difference that is not a number or a missing word does not fail it.
    let p = new_project(|_| {});
    let mut providers = fake::providers(&ffmpeg());
    providers.transcriber = std::sync::Arc::new(Mishearing {
        inner: providers.transcriber.clone(),
        from: "lab,",
        to: "lap,",
    });
    let report = engine(&p, providers, Caps::default())
        .generate(&strict)
        .await
        .unwrap();
    assert!(report.failed.is_empty(), "{:?}", report.failed);
}

#[tokio::test]
async fn a_strict_voice_check_fails_a_scene_whose_voice_could_not_be_checked() {
    let strict = Options {
        voice_check: topslate_pipeline::VoiceCheck::Block,
        ..Options::default()
    };

    // Word timings switched off: nothing was heard, so strict cannot say the voice is right.
    let p = new_project(|_| {});
    let scenes = store(&p).project().sequence.scenes.len();
    let unheard = Options {
        transcribe: false,
        ..strict.clone()
    };
    let report = engine(&p, fake::providers(&ffmpeg()), Caps::default())
        .generate(&unheard)
        .await
        .unwrap();
    assert_eq!(report.failed.len(), scenes, "{:?}", report.failed);
    for (_, reason) in &report.failed {
        assert!(
            reason.contains("could not be checked") && reason.contains("--transcribe"),
            "{reason}"
        );
    }

    // The same choice without strict is still a success.
    let p = new_project(|_| {});
    let lenient = Options {
        transcribe: false,
        ..Options::default()
    };
    let report = engine(&p, fake::providers(&ffmpeg()), Caps::default())
        .generate(&lenient)
        .await
        .unwrap();
    assert!(report.failed.is_empty(), "{:?}", report.failed);

    // The transcriber is unavailable: strict fails those scenes too.
    let p = new_project(|_| {});
    let mut script = fake::Script::default();
    for _ in 0..4 {
        script = script.transcribe_fails(ProviderError::Unsupported("not here".into()));
    }
    let report = engine(&p, fake::scripted(&ffmpeg(), None, script), Caps::default())
        .generate(&strict)
        .await
        .unwrap();
    assert!(!report.failed.is_empty());
    for (_, reason) in &report.failed {
        assert!(reason.contains("could not be checked"), "{reason}");
    }
}

#[test]
fn status_times_a_hindi_narration_at_the_devanagari_speed_in_the_data() {
    // 59 visible characters on a 3 s scene: fine at 23.5 a second (2.5 s), too fast at 15 (3.9 s).
    // The data decides which.
    let p = new_project(|spec| {
        spec.front.scenes[0].narration =
            "आज हर लिथियम आयन बैटरी अपने आयनों को एक ज्वलनशील तरल से गुज़ारती है".to_string();
        spec.front.scenes[0].duration_sec = 3.0;
    });
    let too_fast = |data: topslate_data::Data| {
        let e = Engine::open(
            &p.dir,
            fake::providers(&ffmpeg()),
            ffmpeg(),
            data,
            parts(Caps::default()),
        )
        .unwrap();
        e.status()
            .unwrap()
            .problems
            .into_iter()
            .filter(|problem| problem.kind == topslate_core::ProblemKind::NarrationTooFast)
            .filter(|problem| {
                problem
                    .scene
                    .as_ref()
                    .is_some_and(|s| s.as_str() == "scene_01")
            })
            .count()
    };
    // The shipped data reads Devanagari at 15 a second (F10): too fast.
    assert_eq!(too_fast(topslate_data::load().unwrap()), 1);
    let mut faster = topslate_data::load().unwrap();
    faster.captions.reading.others = vec![(topslate_core::Script::Devanagari, 23.5)];
    assert_eq!(too_fast(faster), 0);
}
