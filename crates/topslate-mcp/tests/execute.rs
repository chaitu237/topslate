//! Running a tool call without the protocol: what the agent loop uses.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use topslate_core::Micros;
use topslate_mcp::{
    CallError, Executed, Level, Roots, Runner, Tool, ToolArgs, execute, tool_specs,
};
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

fn runner(s: &Setup, script: &str, level: Level) -> Runner {
    let program: &Path = &s.dir.join("fake-topslate");
    fs::write(program, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(program, fs::Permissions::from_mode(0o755)).unwrap();
    Runner::new(
        program.to_path_buf(),
        Roots::new(std::slice::from_ref(&s.root)).unwrap(),
        Micros(1_000_000),
    )
    .at_level(level)
}

fn args(value: Value) -> ToolArgs {
    serde_json::from_value(value).unwrap()
}

const PROJECT: &str = r#"{"project": "batteries.topslate"}"#;

#[test]
fn a_command_that_finishes_gives_its_json() {
    let s = setup();
    let r = runner(&s, r#"echo '{"scenes": 4}'"#, Level::Make);
    let done = execute(
        &r,
        Tool::Status,
        &args(serde_json::from_str(PROJECT).unwrap()),
    )
    .unwrap();
    assert_eq!(done, Executed::Done(json!({"scenes": 4})));
}

#[test]
fn a_spend_nobody_approved_comes_back_as_a_price_not_an_error() {
    let s = setup();
    let r = runner(
        &s,
        r#"echo '{"error":{"code":"needs_approval","message":"This would spend $0.78","estimate":780800}}'; exit 3"#,
        Level::Make,
    );
    match execute(
        &r,
        Tool::Generate,
        &args(serde_json::from_str(PROJECT).unwrap()),
    )
    .unwrap()
    {
        Executed::NeedsApproval { estimate, message } => {
            assert_eq!(estimate, Some(780_800));
            assert!(message.contains("$0.78"));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_command_that_ran_and_failed_gives_its_error() {
    let s = setup();
    let r = runner(
        &s,
        r#"echo '{"error":{"code":"blocked","message":"no pictures yet"}}'; exit 4"#,
        Level::Make,
    );
    match execute(
        &r,
        Tool::Render,
        &args(serde_json::from_str(PROJECT).unwrap()),
    )
    .unwrap()
    {
        Executed::Failed { error } => assert_eq!(error["error"]["code"], "blocked"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_policy_and_the_guard_refuse_before_anything_runs_and_the_rule_is_named() {
    let s = setup();
    let marker = s.dir.join("ran");
    let script = format!("touch '{}'; echo '{{}}'", marker.display());
    // Level 0 may not generate or render.
    let r = runner(&s, &script, Level::Advise);
    for tool in [Tool::Generate, Tool::Render] {
        match execute(&r, tool, &args(serde_json::from_str(PROJECT).unwrap())) {
            Err(CallError::Policy { rule, message }) => {
                assert_eq!(rule, "level-too-low");
                assert!(message.contains("needs level"), "{message}");
            }
            other => panic!("{tool:?}: {other:?}"),
        }
    }
    // A project outside the folders is the guard's refusal.
    let outside = execute(
        &r,
        Tool::Status,
        &args(json!({"project": "../elsewhere.topslate"})),
    );
    assert!(matches!(outside, Err(CallError::Guard(_))), "{outside:?}");
    assert!(!marker.exists(), "the command must not have run");
}

#[test]
fn the_spec_tools_read_and_write_through_the_same_checks() {
    let s = setup();
    let r = runner(&s, "echo '{}'", Level::Draft);
    match execute(
        &r,
        Tool::SpecRead,
        &args(serde_json::from_str(PROJECT).unwrap()),
    )
    .unwrap()
    {
        Executed::Done(value) => assert_eq!(
            value["spec"],
            fs::read_to_string(s.project.join("video.spec.md")).unwrap()
        ),
        other => panic!("{other:?}"),
    }
    let edited = SPEC.replacen("Conventional liquid", "Ordinary liquid", 1);
    let wrote = execute(
        &r,
        Tool::SpecWrite,
        &args(json!({"project": "batteries.topslate", "content": edited})),
    );
    assert!(matches!(wrote, Ok(Executed::Done(_))), "{wrote:?}");
    let at_zero = runner(&s, "echo '{}'", Level::Advise);
    let refused = execute(
        &at_zero,
        Tool::SpecWrite,
        &args(json!({"project": "batteries.topslate", "content": SPEC})),
    );
    assert!(
        matches!(
            refused,
            Err(CallError::Policy {
                rule: "level-too-low",
                ..
            })
        ),
        "{refused:?}"
    );
    assert_eq!(
        fs::read_to_string(s.project.join("video.spec.md")).unwrap(),
        edited
    );
}

#[test]
fn the_tools_are_described_for_a_model_with_their_effects_and_schemas() {
    let specs = tool_specs();
    let names: Vec<&str> = specs.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "status",
            "estimate",
            "generate",
            "render",
            "spec_read",
            "spec_write",
            "commands",
            "edit",
            "undo",
            "redo"
        ]
    );
    for spec in &specs {
        assert_eq!(spec.schema["type"], "object", "{}", spec.name);
        assert_eq!(spec.schema["additionalProperties"], false, "{}", spec.name);
        assert!(spec.description.contains("Effects:"), "{}", spec.name);
    }
    let generate = specs.iter().find(|t| t.name == "generate").unwrap();
    assert!(generate.description.contains("SPENDS MONEY"));
    assert!(generate.schema["properties"]["approve_dollars"].is_object());
}
