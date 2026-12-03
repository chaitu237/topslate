//! The agent loop driving the real `topslate` program with free stand-in providers: nothing is spent.
//! The model is a script; everything else (the folder guard, the policy, the commands) is real.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use assert_cmd::Command;
use serde_json::json;
use topslate_agent::testing::{ScriptedModel, Step};
use topslate_agent::{Agent, CancelFlag, Event, Limits, MemoryObserver, Outcome, Task};
use topslate_core::Micros;
use topslate_mcp::{Level, Roots, Runner};

const SPEC: &str = include_str!("../../topslate-spec/tests/fixtures/prototype.video.spec.md");

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn studio() -> Command {
    let mut command = assert_cmd::cargo::cargo_bin_cmd!("topslate");
    command
        .env("TOPSLATE_FFMPEG_DIR", root().join("tools/ffmpeg/out/bin"))
        .env("TOPSLATE_KEYCHAIN", "off");
    command
}

fn agent(model: Arc<ScriptedModel>, work: &Path, level: Level) -> Agent {
    let program = assert_cmd::cargo::cargo_bin!("topslate").to_path_buf();
    let data = topslate_data::load().unwrap();
    Agent {
        runner: Arc::new(
            Runner::new(
                program,
                Roots::new(&[work.to_path_buf()]).unwrap(),
                Micros(1_000_000),
            )
            .at_level(level),
        ),
        model,
        limits: Limits::from_data(&data),
        data,
    }
}

fn make_project(work: &Path) {
    fs::create_dir_all(work).unwrap();
    let spec = work.join("batteries.video.spec.md");
    fs::write(&spec, SPEC).unwrap();
    let made = studio()
        .arg("new")
        .arg(work.join("batteries.topslate"))
        .arg("--spec")
        .arg(&spec)
        .output()
        .unwrap();
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
}

fn project() -> serde_json::Value {
    json!({"project": "batteries.topslate"})
}

fn free(extra: serde_json::Value) -> serde_json::Value {
    let mut given = json!({"project": "batteries.topslate", "stand_in": "free"});
    given
        .as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    given
}

#[tokio::test]
async fn a_scripted_agent_makes_a_video_with_the_real_program_and_spends_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let work = tmp.path().canonicalize().unwrap().join("work");
    make_project(&work);
    let model = Arc::new(ScriptedModel::new(vec![
        Step::Call("status", project()),
        Step::Call("estimate", free(json!({}))),
        Step::Call("generate", free(json!({}))),
        Step::Call(
            "render",
            json!({"project": "batteries.topslate", "presets": ["draft-360"]}),
        ),
        Step::Say("The video is made.".into()),
    ]));
    let agent = agent(model.clone(), &work, Level::Make);
    let mut observer = MemoryObserver::default();
    let report = agent
        .run(
            Task {
                text: "make the video".into(),
                approval: None,
            },
            &mut observer,
            &CancelFlag::default(),
        )
        .await;
    assert_eq!(
        report.outcome,
        Outcome::Done {
            answer: "The video is made.".into()
        },
        "{:?}",
        observer.events
    );
    assert_eq!(report.steps, 5);
    let renders = work.join("batteries.topslate/renders");
    let made: Vec<String> = fs::read_dir(&renders)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(made.iter().any(|n| n.ends_with(".mp4")), "{made:?}");
    // Every tool answer reached the model as data, and none failed.
    assert!(
        observer.events.iter().all(|e| !matches!(
            e,
            Event::ToolEnded {
                kind: "failed" | "refused" | "mistake",
                ..
            }
        )),
        "{:?}",
        observer.events
    );
}

#[tokio::test]
async fn at_the_draft_level_the_same_script_is_stopped_at_generate_and_nothing_is_made() {
    let tmp = tempfile::tempdir().unwrap();
    let work = tmp.path().canonicalize().unwrap().join("work");
    make_project(&work);
    let model = Arc::new(ScriptedModel::new(vec![
        Step::Call("status", project()),
        Step::Call("generate", free(json!({}))),
        Step::Call("generate", free(json!({"voice": "Kore"}))),
        Step::Say("never".into()),
    ]));
    let agent = agent(model.clone(), &work, Level::Draft);
    let mut observer = MemoryObserver::default();
    let report = agent
        .run(
            Task {
                text: "make the video".into(),
                approval: None,
            },
            &mut observer,
            &CancelFlag::default(),
        )
        .await;
    assert!(
        matches!(report.outcome, Outcome::Refused { ref rule, step: 2, .. } if rule == "level-too-low"),
        "{:?}",
        report.outcome
    );
    assert_eq!(model.turns_asked(), 2);
    assert_eq!(model.unused(), 2);
    let media = work.join("batteries.topslate/media");
    assert_eq!(
        fs::read_dir(&media).map_or(0, |d| d.count()),
        0,
        "nothing was made"
    );
}
