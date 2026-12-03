//! From a brief to a proposed script.

use std::path::PathBuf;
use std::sync::Arc;

use serde_json::{Value, json};
use topslate_core::{Flicks, Micros};
use topslate_jobs::{Caps, MemoryLedger, TokioPause};
use topslate_media::Ffmpeg;
use topslate_pipeline::{Engine, PipelineError, RunnerParts};
use topslate_providers::{Providers, fake};
use topslate_secrets::Redactor;
use topslate_spec::VideoSpec;
use topslate_store::{JobState, ProjectStore};

fn ffmpeg() -> Ffmpeg {
    Ffmpeg::locate().unwrap_or_else(|e| panic!("{e}. Build it with: bash tools/ffmpeg/build.sh"))
}

struct Project {
    _tmp: tempfile::TempDir,
    dir: PathBuf,
}

fn new_project() -> Project {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("batteries.topslate");
    let spec = VideoSpec::from_brief(
        "Solid-state batteries",
        "solid-state batteries",
        "Stack pressure, not chemistry, is the real bottleneck.",
        "proj_research_test",
    )
    .unwrap();
    drop(ProjectStore::create(&dir, &spec).unwrap());
    Project { _tmp: tmp, dir }
}

fn engine(p: &Project, providers: Providers, caps: Caps) -> Engine {
    let parts = RunnerParts {
        caps,
        ledger: Arc::new(MemoryLedger::default()),
        pause: Arc::new(TokioPause),
        redactor: Redactor::default(),
    };
    Engine::open(
        &p.dir,
        providers,
        ffmpeg(),
        topslate_data::load().unwrap(),
        parts,
    )
    .unwrap()
}

fn store(p: &Project) -> ProjectStore {
    ProjectStore::open(&p.dir).unwrap()
}

fn answer(scenes: Value) -> Value {
    json!({ "scenes": scenes })
}

fn three_scenes() -> Value {
    answer(json!([
        { "title": "Separators", "narration": "Ceramic separators block lithium dendrites.", "camera": "push_in_35mm", "style": "documentary_evidence", "callout": "450 Wh/kg", "seconds": 8 },
        { "title": "Pressure", "narration": "Stack pressure keeps the layers in contact.", "camera": "ots_50mm", "style": "blueprint_technical", "seconds": 8 },
        { "title": "Factories", "narration": "Dry-room manufacturing is the next hurdle.", "camera": "closeup_85mm", "style": "data_motion", "seconds": 8 }
    ]))
}

fn scripted(answer: Value) -> Providers {
    fake::scripted(
        &ffmpeg(),
        None,
        fake::Script::default().text_returns(answer),
    )
}

#[tokio::test]
async fn research_fills_the_spec_with_scenes_and_keeps_sources() {
    let p = new_project();
    let before = store(&p).spec().clone();
    let e = engine(&p, scripted(three_scenes()), Caps::default());
    let report = e.research(3, 24).await.unwrap();
    assert_eq!(
        (report.claims, report.unsourced, report.scenes_written),
        (2, 1, 3)
    );
    assert_eq!((report.made, report.reused), (2, 0));
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);

    let s = store(&p);
    let scenes = &s.project().sequence.scenes;
    assert_eq!(
        scenes.iter().map(|x| x.title.as_str()).collect::<Vec<_>>(),
        ["Separators", "Pressure", "Factories"]
    );
    assert_eq!(scenes[0].id.as_str(), "scene_01");
    assert_eq!(scenes[0].callout.as_deref(), Some("450 Wh/kg"));
    assert_eq!(scenes[1].callout, None);
    assert_eq!(scenes[2].camera_rig, "closeup_85mm");
    assert_eq!(scenes[0].duration, Flicks::from_millis(8_000));
    assert_eq!(scenes[0].target_duration, Flicks::from_millis(8_000));

    // The proposal is in the spec file a person reads, and the research is kept.
    let file = std::fs::read_to_string(p.dir.join("video.spec.md")).unwrap();
    assert!(
        file.contains("Separators") && file.contains("Factories"),
        "{file}"
    );
    let research: Value = serde_json::from_str(&s.research_json().unwrap().unwrap()).unwrap();
    assert_eq!(research["research"]["claims"].as_array().unwrap().len(), 2);

    // Research reads the brief and writes the script: the brief digest is
    // unchanged and only the script digest moves.
    assert_eq!(s.spec().brief_digest(), before.brief_digest());
    assert_ne!(s.spec().script_digest(), before.script_digest());

    // One undo puts the placeholder script back.
    let mut s = s;
    assert!(s.undo().unwrap());
    assert_eq!(s.project().sequence.scenes.len(), 1);
    assert_eq!(s.project().sequence.scenes[0].title, "Untitled scene");
}

#[tokio::test]
async fn a_storyboard_that_does_not_fit_the_schema_is_rejected_and_nothing_changes() {
    let p = new_project();
    let e = engine(&p, scripted(json!({ "scenes": "lots" })), Caps::default());
    let revision = store(&p).revision();
    match e.research(3, 24).await {
        Err(PipelineError::Job(reason)) => assert!(reason.contains("scenes"), "{reason}"),
        other => panic!("{other:?}"),
    }
    let s = store(&p);
    assert_eq!(s.revision(), revision);
    let states: Vec<(String, JobState)> = s
        .jobs()
        .unwrap()
        .into_iter()
        .map(|j| (j.kind, j.state))
        .collect();
    assert_eq!(
        states,
        [
            ("research".into(), JobState::Succeeded),
            ("storyboard".into(), JobState::Failed)
        ]
    );

    // A bad answer is not kept: trying again asks again (and the research is reused).
    let again = engine(&p, scripted(three_scenes()), Caps::default());
    let report = again.research(3, 24).await.unwrap();
    assert_eq!((report.made, report.reused), (1, 1));
    // Too few or too many scenes do not fit either.
    let p2 = new_project();
    let many = answer(Value::Array((0..20).map(|i| json!({ "title": format!("s{i}"), "narration": "words here", "camera": "default", "style": "x", "seconds": 5 })).collect()));
    assert!(
        engine(&p2, scripted(many), Caps::default())
            .research(3, 24)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn a_camera_name_the_table_does_not_know_becomes_the_default_with_a_warning() {
    let p = new_project();
    let mut scenes = three_scenes();
    scenes["scenes"][1]["camera"] = json!("crane_over_the_moon");
    let report = engine(&p, scripted(scenes), Caps::default())
        .research(3, 24)
        .await
        .unwrap();
    assert_eq!(report.warnings.len(), 1);
    assert!(
        report.warnings[0].contains("crane_over_the_moon")
            && report.warnings[0].contains("scene 2"),
        "{:?}",
        report.warnings
    );
    assert_eq!(store(&p).project().sequence.scenes[1].camera_rig, "default");
}

#[tokio::test]
async fn model_text_is_never_used_as_a_path_or_markup() {
    let p = new_project();
    let nasty = "../../etc/passwd <script>alert(1)</script>";
    let mut scenes = three_scenes();
    scenes["scenes"][0]["title"] = json!(nasty);
    scenes["scenes"][0]["narration"] =
        json!("Line one.\nLine two with \"quotes\" and: colons # and hashes.");
    scenes["scenes"][0]["style"] = json!("../../style");
    let report = engine(&p, scripted(scenes), Caps::default())
        .research(3, 24)
        .await
        .unwrap();
    assert!(report.scenes_written == 3);

    // Everything stays text: ids are made here, the spec file still parses, nothing was created elsewhere.
    let file = std::fs::read_to_string(p.dir.join("video.spec.md")).unwrap();
    let parsed = VideoSpec::parse(&file).unwrap();
    assert_eq!(parsed.front.scenes[0].id, "scene_01");
    assert_eq!(parsed.front.scenes[0].title, nasty);
    assert!(parsed.front.scenes[0].narration.contains("Line one."));
    assert!(
        !parsed.front.scenes[0].narration.contains('\n'),
        "line breaks are flattened"
    );
    let parent = p.dir.parent().unwrap();
    let names: Vec<String> = std::fs::read_dir(parent)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        names,
        ["batteries.topslate"],
        "nothing is created beside the project"
    );
    assert!(!parent.join("etc").exists());
}

#[tokio::test]
async fn research_does_not_reopen_itself() {
    let p = new_project();
    let e = engine(&p, scripted(three_scenes()), Caps::default());
    e.research(3, 24).await.unwrap();
    let (revision, brief) = {
        let s = store(&p);
        (s.revision(), s.spec().brief_digest())
    };
    // The same brief asks nothing again, whatever the stand-in would now say.
    let again = engine(&p, fake::providers(&ffmpeg()), Caps::default());
    let report = again.research(3, 24).await.unwrap();
    assert_eq!(
        (report.made, report.reused, report.spent),
        (0, 2, Micros::ZERO)
    );
    let s = store(&p);
    assert_eq!(s.revision(), revision, "the same script changes nothing");
    assert_eq!(s.spec().brief_digest(), brief);
    // A different size of video is a different question.
    let other = again.research(5, 40).await.unwrap();
    assert_eq!(
        other.made, 1,
        "the research is reused, the storyboard is asked again"
    );
}

#[tokio::test]
async fn the_estimate_covers_both_calls_and_crossing_a_cap_stops_before_any_spend() {
    let p = new_project();
    let file = topslate_data::load().unwrap().gemini;
    let priced = || fake::priced(&ffmpeg(), &file);
    let e = engine(
        &p,
        priced(),
        Caps {
            project: Micros(1_000),
            day: Micros(5_000_000),
        },
    );
    let estimate = e.research_estimate(12, 80).unwrap();
    assert!(
        estimate > Micros(14_000),
        "a search costs $0.014 on top of the text: {estimate}"
    );
    match e.research(12, 80).await {
        Err(PipelineError::NeedsApproval { which, .. }) => assert_eq!(which, "project"),
        other => panic!("{other:?}"),
    }
    assert!(
        store(&p)
            .jobs()
            .unwrap()
            .iter()
            .all(|j| j.state != JobState::Succeeded)
    );

    let e = engine(&p, priced(), Caps::default());
    let report = e.research(12, 80).await.unwrap();
    assert!(report.spent > Micros::ZERO);
    assert_eq!(e.research_estimate(12, 80).unwrap(), Micros::ZERO);
}
