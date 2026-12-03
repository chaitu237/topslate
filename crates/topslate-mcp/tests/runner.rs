//! Running the real command, with a stand-in program that only reports what it was given.

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;

use serde_json::json;
use topslate_core::Micros;
use topslate_mcp::{CallError, Outcome, Roots, Runner, Tool, ToolArgs, command_line};
use topslate_spec::VideoSpec;
use topslate_store::ProjectStore;

const SPEC: &str = include_str!("../../topslate-spec/tests/fixtures/prototype.video.spec.md");

struct Setup {
    _tmp: tempfile::TempDir,
    dir: PathBuf,
    root: PathBuf,
    project: PathBuf,
}

fn setup() -> Setup {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().canonicalize().unwrap();
    let root = dir.join("work");
    let project = root.join("batteries.topslate");
    fs::create_dir_all(&root).unwrap();
    ProjectStore::create(&project, &VideoSpec::parse(SPEC).unwrap()).unwrap();
    Setup {
        _tmp: tmp,
        dir,
        root,
        project,
    }
}

fn program(dir: &Path, script: &str) -> PathBuf {
    let path = dir.join("fake-topslate");
    fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn runner(s: &Setup, script: &str) -> Runner {
    Runner::new(
        program(&s.dir, script),
        Roots::new(std::slice::from_ref(&s.root)).unwrap(),
        Micros(1_000_000),
    )
}

fn args(value: serde_json::Value) -> ToolArgs {
    serde_json::from_value(value).unwrap()
}

/// Prints its own arguments as JSON.
const ECHO: &str = r#"printf '{"args":['; first=1; for a in "$@"; do [ $first = 0 ] && printf ','; first=0; printf '"%s"' "$a"; done; printf ']}\n'"#;

#[test]
fn the_command_is_run_with_exactly_the_checked_arguments_and_its_json_comes_back() {
    let s = setup();
    let r = runner(&s, ECHO);
    let outcome = r
        .call(Tool::Generate, &args(json!({"project": "batteries.topslate", "approve_dollars": 0.5, "stand_in": "priced"})))
        .unwrap();
    let Outcome::Done(value) = outcome else {
        panic!("{outcome:?}")
    };
    assert_eq!(
        value["args"],
        json!([
            "generate",
            s.project.to_str().unwrap(),
            "--stand-in=priced",
            "--approve=0.50",
            "--json"
        ])
    );
}

#[test]
fn generate_without_approval_is_run_without_one_and_the_answer_is_the_price() {
    let s = setup();
    let script = format!(
        r#"echo "$@" >> '{log}'; echo '{{"error":{{"code":"needs_approval","message":"This would spend $0.78","estimate":780800}}}}'; exit 3"#,
        log = s.dir.join("calls.log").display()
    );
    let r = runner(&s, &script);
    let outcome = r
        .call(
            Tool::Generate,
            &args(json!({"project": "batteries.topslate"})),
        )
        .unwrap();
    let Outcome::NeedsApproval {
        estimate, message, ..
    } = outcome
    else {
        panic!("{outcome:?}")
    };
    assert_eq!(estimate, Some(780_800));
    assert!(message.contains("$0.78"), "{message}");
    let log = fs::read_to_string(s.dir.join("calls.log")).unwrap();
    assert!(!log.contains("approve"), "{log}");
    assert_eq!(log.lines().count(), 1, "the command ran once and only once");
}

#[test]
fn a_command_that_fails_comes_back_as_a_failure_with_its_own_words() {
    let s = setup();
    let failing = runner(
        &s,
        r#"echo '{"error":{"code":"usage","message":"not a project"}}'; echo "not a project" >&2; exit 2"#,
    );
    let outcome = failing
        .call(
            Tool::Status,
            &args(json!({"project": "batteries.topslate"})),
        )
        .unwrap();
    let Outcome::Failed { error } = outcome else {
        panic!("{outcome:?}")
    };
    assert_eq!(error["error"]["code"], "usage");

    // Output that is not JSON still gives the agent the end of what the command said.
    let garbled = runner(&s, r#"echo "oops, not json"; echo "disk full" >&2; exit 1"#);
    let outcome = garbled
        .call(
            Tool::Status,
            &args(json!({"project": "batteries.topslate"})),
        )
        .unwrap();
    let Outcome::Failed { error } = outcome else {
        panic!("{outcome:?}")
    };
    let text = error["error"]["message"].as_str().unwrap();
    assert!(text.contains("disk full"), "{text}");
    assert_eq!(error["error"]["code"], "failed");

    // Exit 0 with output that is not JSON is not a success either.
    let silent = runner(&s, "echo nothing useful");
    assert!(matches!(
        silent
            .call(
                Tool::Status,
                &args(json!({"project": "batteries.topslate"}))
            )
            .unwrap(),
        Outcome::Failed { .. }
    ));
}

#[test]
fn a_program_that_cannot_start_is_refused_in_words() {
    let s = setup();
    let r = Runner::new(
        s.dir.join("no-such-program"),
        Roots::new(std::slice::from_ref(&s.root)).unwrap(),
        Micros(1_000_000),
    );
    let error = r
        .call(
            Tool::Status,
            &args(json!({"project": "batteries.topslate"})),
        )
        .unwrap_err();
    assert!(matches!(error, CallError::Refused(_)), "{error:?}");
}

#[test]
fn a_project_swapped_for_a_link_after_the_command_was_built_is_not_run() {
    let s = setup();
    let marker = s.dir.join("ran");
    let r = runner(&s, &format!("touch '{}'; echo '{{}}'", marker.display()));
    let line = command_line(
        Tool::Status,
        &args(json!({"project": "batteries.topslate"})),
        r.roots(),
        Micros(1_000_000),
    )
    .unwrap();

    // Between building the command and starting it, a link to a project outside takes the place.
    let outside = s.dir.join("private").join("secret.topslate");
    fs::create_dir_all(outside.parent().unwrap()).unwrap();
    ProjectStore::create(&outside, &VideoSpec::parse(SPEC).unwrap()).unwrap();
    fs::rename(&s.project, s.root.join("moved.topslate")).unwrap();
    symlink(&outside, &s.project).unwrap();

    let error = r.start(&line).unwrap_err();
    assert!(matches!(error, CallError::Guard(_)), "{error:?}");
    assert!(!marker.exists(), "the command was started anyway");
}

#[test]
fn commands_run_one_at_a_time() {
    let s = setup();
    let log = s.dir.join("order.log");
    let r = Arc::new(runner(
        &s,
        &format!(
            "echo start >> '{log}'; sleep 0.4; echo end >> '{log}'; echo '{{}}'",
            log = log.display()
        ),
    ));
    let threads: Vec<_> = (0..3)
        .map(|_| {
            let r = r.clone();
            thread::spawn(move || {
                r.call(
                    Tool::Status,
                    &args(json!({"project": "batteries.topslate"})),
                )
                .unwrap()
            })
        })
        .collect();
    for t in threads {
        assert!(matches!(t.join().unwrap(), Outcome::Done(_)));
    }
    let order = fs::read_to_string(&log).unwrap();
    assert_eq!(order, "start\nend\nstart\nend\nstart\nend\n");
}

#[test]
fn a_long_error_output_in_another_script_is_cut_between_characters_not_inside_one() {
    let s = setup();
    // 3000 Devanagari letters (3 bytes each): the 2000 bytes kept would start inside a letter.
    let hindi = runner(
        &s,
        r#"i=0; while [ $i -lt 3000 ]; do printf 'अ' >&2; i=$((i+1)); done; exit 1"#,
    );
    let outcome = hindi
        .call(
            Tool::Status,
            &args(json!({"project": "batteries.topslate"})),
        )
        .unwrap();
    let Outcome::Failed { error } = outcome else {
        panic!("{outcome:?}")
    };
    let text = error["error"]["message"].as_str().unwrap();
    let kept = text.chars().filter(|c| *c == 'अ').count();
    // 2000 bytes hold 666 whole letters; nothing else may be left of the cut.
    assert_eq!(kept, 666, "{}", text.chars().take(80).collect::<String>());
    assert!(!text.contains('\u{fffd}'));
}
