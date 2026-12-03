//! What a chat needs from the loop: to go on from an earlier conversation, to hand the conversation
//! back, and to rebuild it from the audit log of an earlier session.

use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use topslate_agent::testing::{ScriptedModel, Step};
use topslate_agent::{
    Agent, AuditLog, CancelFlag, Limits, MemoryObserver, Message, Outcome, RunOptions, Task,
    history_from_log,
};
use topslate_core::Micros;
use topslate_mcp::{Level, Roots, Runner};
use topslate_secrets::Redactor;
use topslate_spec::VideoSpec;
use topslate_store::ProjectStore;

const SPEC: &str = include_str!("../../topslate-spec/tests/fixtures/prototype.video.spec.md");

const PROGRAM: &str = r#"case "$1" in
  status) echo '{"scenes":4}';;
  render) echo '{"error":{"code":"blocked","message":"pictures are missing"}}'; exit 4;;
  generate) echo '{"error":{"code":"needs_approval","message":"This would spend about $0.78","estimate":780800}}'; exit 3;;
  *) echo '{}';;
esac"#;

struct Setup {
    _tmp: tempfile::TempDir,
    dir: PathBuf,
    root: PathBuf,
}

fn setup() -> Setup {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().canonicalize().unwrap();
    let root = dir.join("work");
    fs::create_dir_all(&root).unwrap();
    ProjectStore::create(
        &root.join("batteries.topslate"),
        &VideoSpec::parse(SPEC).unwrap(),
    )
    .unwrap();
    Setup {
        _tmp: tmp,
        dir,
        root,
    }
}

fn agent(s: &Setup, model: Arc<ScriptedModel>, level: Level) -> Agent {
    let program = s.dir.join("fake-topslate");
    fs::write(&program, format!("#!/bin/sh\n{PROGRAM}\n")).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    let data = topslate_data::load().unwrap();
    Agent {
        runner: Arc::new(
            Runner::new(
                program,
                Roots::new(std::slice::from_ref(&s.root)).unwrap(),
                Micros(1_000_000),
            )
            .at_level(level),
        ),
        model,
        limits: Limits::from_data(&data),
        data,
    }
}

fn project() -> Value {
    json!({"project": "batteries.topslate"})
}

fn task(text: &str) -> Task {
    Task {
        text: text.into(),
        approval: None,
    }
}

#[tokio::test]
async fn a_conversation_goes_on_from_what_was_said_before_and_is_handed_back_whole() {
    let s = setup();
    let model = Arc::new(ScriptedModel::new(vec![
        Step::Call("status", project()),
        Step::Say("Four scenes.".into()),
        Step::Say("Yes, four.".into()),
    ]));
    let a = agent(&s, model.clone(), Level::Make);
    let first = a
        .run(
            task("how many scenes?"),
            &mut MemoryObserver::default(),
            &CancelFlag::default(),
        )
        .await;
    assert!(matches!(first.outcome, Outcome::Done { .. }));
    // The whole conversation comes back: the question, the call, its answer, the reply.
    assert_eq!(first.messages.len(), 4, "{:?}", first.messages);
    assert!(matches!(&first.messages[0], Message::User(t) if t == "how many scenes?"));
    assert!(matches!(&first.messages[1], Message::Assistant { calls, .. } if calls.len() == 1));
    assert!(matches!(
        &first.messages[2],
        Message::ToolResult {
            is_error: false,
            ..
        }
    ));
    assert!(
        matches!(&first.messages[3], Message::Assistant { text, calls, .. } if text == "Four scenes." && calls.is_empty())
    );
    // The next task is asked in the same conversation.
    let second = a
        .run_with(
            RunOptions {
                history: first.messages.clone(),
                system_suffix: String::new(),
            },
            task("really?"),
            &mut MemoryObserver::default(),
            &CancelFlag::default(),
        )
        .await;
    assert_eq!(second.messages.len(), 6);
    assert_eq!(&second.messages[..4], &first.messages[..]);
    let seen = model.seen();
    assert_eq!(
        seen[2].0.messages,
        [
            first.messages.clone(),
            vec![Message::User("really?".into())]
        ]
        .concat()
    );
}

#[tokio::test]
async fn words_can_be_added_to_the_system_prompt_for_one_run() {
    let s = setup();
    let model = Arc::new(ScriptedModel::new(vec![Step::Say("ok".into())]));
    agent(&s, model.clone(), Level::Make)
        .run_with(
            RunOptions {
                history: vec![],
                system_suffix: "The project is `batteries.topslate`.".into(),
            },
            task("hi"),
            &mut MemoryObserver::default(),
            &CancelFlag::default(),
        )
        .await;
    let system = &model.seen()[0].0.system;
    assert!(
        system.starts_with("You are an assistant that works inside a video studio"),
        "{system}"
    );
    assert!(
        system.ends_with("The project is `batteries.topslate`."),
        "{system}"
    );
}

/// A writer the test can read back.
#[derive(Clone, Default)]
struct Shared(Arc<Mutex<Vec<u8>>>);

impl Write for Shared {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(data);
        Ok(data.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The messages of a conversation without the opaque payload a vendor wants back, which a log does
/// not keep.
fn plain(messages: &[Message]) -> Vec<Message> {
    messages
        .iter()
        .map(|m| match m {
            Message::Assistant { text, calls, .. } => Message::Assistant {
                text: text.clone(),
                calls: calls.clone(),
                vendor: None,
            },
            other => other.clone(),
        })
        .collect()
}

#[tokio::test]
async fn the_conversation_rebuilt_from_a_log_is_the_conversation_that_was_had_whatever_ended_the_run()
 {
    // One scripted run for each way a run can end after tools were used.
    let scripts: Vec<(&str, Level, Vec<Step>)> = vec![
        (
            "done",
            Level::Make,
            vec![
                Step::Call("status", project()),
                Step::Say("Four scenes.".into()),
            ],
        ),
        (
            "a command that failed",
            Level::Make,
            vec![
                Step::Call("render", project()),
                Step::Say("Blocked.".into()),
            ],
        ),
        (
            "a refusal",
            Level::Advise,
            vec![
                Step::Call("status", project()),
                Step::Call("generate", project()),
                Step::Say("never".into()),
            ],
        ),
        (
            "a price",
            Level::Make,
            vec![
                Step::Call("status", project()),
                Step::Call("generate", project()),
                Step::Say("never".into()),
            ],
        ),
        (
            "two calls in one turn, the second refused",
            Level::Advise,
            vec![
                Step::Calls(vec![("status", project()), ("render", project())]),
                Step::Say("never".into()),
            ],
        ),
        (
            "a loop ended in the middle of a turn, one call never made",
            Level::Make,
            vec![
                Step::Calls(vec![
                    ("status", project()),
                    ("status", project()),
                    ("status", project()),
                ]),
                Step::Say("never".into()),
            ],
        ),
        (
            "a mistake told once, then the answer",
            Level::Make,
            vec![
                Step::Call("delete_project", project()),
                Step::Say("Sorry.".into()),
            ],
        ),
    ];
    for (what, level, steps) in scripts {
        let s = setup();
        let kept = Shared::default();
        let mut log = AuditLog::to_writer(Box::new(kept.clone()), Redactor::default());
        let model = Arc::new(ScriptedModel::new(steps));
        let report = agent(&s, model, level)
            .run(task("do the thing"), &mut log, &CancelFlag::default())
            .await;
        let text = String::from_utf8(kept.0.lock().unwrap().clone()).unwrap();
        let rebuilt = history_from_log(&text).unwrap();
        assert!(report.messages.len() >= 2, "{what}: nothing was said");
        assert_eq!(
            rebuilt,
            plain(&report.messages),
            "{what}: {:?}",
            report.outcome
        );
    }
}

#[tokio::test]
async fn two_sessions_in_one_log_are_one_conversation() {
    let s = setup();
    let kept = Shared::default();
    let mut log = AuditLog::to_writer(Box::new(kept.clone()), Redactor::default());
    let a = agent(
        &s,
        Arc::new(ScriptedModel::new(vec![
            Step::Say("One.".into()),
            Step::Say("Two.".into()),
        ])),
        Level::Make,
    );
    let first = a.run(task("first"), &mut log, &CancelFlag::default()).await;
    let second = a
        .run_with(
            RunOptions {
                history: first.messages.clone(),
                ..RunOptions::default()
            },
            task("second"),
            &mut log,
            &CancelFlag::default(),
        )
        .await;
    let text = String::from_utf8(kept.0.lock().unwrap().clone()).unwrap();
    // The second run started with the first's messages: only what is new is a new `started` in the
    // log, and the rebuilt conversation has each question once.
    let rebuilt = history_from_log(&text).unwrap();
    assert_eq!(rebuilt, plain(&second.messages));
    assert_eq!(
        rebuilt
            .iter()
            .filter(|m| matches!(m, Message::User(_)))
            .count(),
        2
    );
}

#[test]
fn a_log_that_is_not_a_log_is_refused_with_the_line_that_is_wrong() {
    let error =
        history_from_log("{\"event\":\"started\",\"task\":\"x\"}\nthis is not json\n").unwrap_err();
    assert!(error.contains("line 2"), "{error}");
    let error = history_from_log("{\"event\":\"mystery\"}\n").unwrap_err();
    assert!(
        error.contains("line 1") && error.contains("mystery"),
        "{error}"
    );
    assert_eq!(history_from_log("").unwrap(), Vec::<Message>::new());
}
