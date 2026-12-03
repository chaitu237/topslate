//! The checks on every argument, and the exact command each tool becomes.

use std::fs;
use std::path::PathBuf;

use serde_json::{Value, json};
use topslate_core::Micros;
use topslate_mcp::{CallError, CommandLine, Roots, Tool, ToolArgs, command_line};
use topslate_spec::VideoSpec;
use topslate_store::ProjectStore;

const SPEC: &str = include_str!("../../topslate-spec/tests/fixtures/prototype.video.spec.md");
const ONE_DOLLAR: Micros = Micros(1_000_000);

struct Setup {
    _tmp: tempfile::TempDir,
    roots: Roots,
    project: PathBuf,
}

fn setup() -> Setup {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap().join("work");
    let project = root.join("batteries.topslate");
    fs::create_dir_all(&root).unwrap();
    ProjectStore::create(&project, &VideoSpec::parse(SPEC).unwrap()).unwrap();
    let roots = Roots::new(&[root]).unwrap();
    Setup {
        _tmp: tmp,
        roots,
        project,
    }
}

fn line(s: &Setup, tool: Tool, args: Value) -> Result<CommandLine, CallError> {
    let args: ToolArgs = serde_json::from_value(args).unwrap();
    command_line(tool, &args, &s.roots, ONE_DOLLAR)
}

fn argv(s: &Setup, tool: Tool, args: Value) -> Vec<String> {
    line(s, tool, args).unwrap().argv
}

fn refused(s: &Setup, tool: Tool, args: Value) -> String {
    match line(s, tool, args.clone()) {
        Err(e) => e.to_string(),
        Ok(l) => panic!("accepted {args} as {:?}", l.argv),
    }
}

#[test]
fn there_are_exactly_ten_tools_and_none_can_delete_change_a_cap_or_read_the_key() {
    // Seven until 2026-11-16, when the owner added `edit` (without delete), `undo` and `redo`
    // (Question 44 in docs/plan/PROGRESS.md). Any other change to this list needs the owner's yes.
    let names: Vec<&str> = Tool::ALL.iter().map(|t| t.name()).collect();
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
    for name in &names {
        for forbidden in [
            "delete", "remove", "cap", "key", "new", "research", "run", "doctor",
        ] {
            assert!(!name.contains(forbidden), "{name} looks like {forbidden}");
        }
        assert_eq!(Tool::from_name(name).unwrap().name(), *name);
    }
    for unknown in ["delete_project", "key", "set_cap", "run", ""] {
        assert!(Tool::from_name(unknown).is_none(), "{unknown}");
    }
    assert!(!Tool::SpecRead.runs_command() && !Tool::SpecWrite.runs_command());
    assert!(Tool::Generate.runs_command() && Tool::Commands.runs_command());
}

#[test]
fn each_tool_becomes_the_real_command_with_the_resolved_project_path() {
    let s = setup();
    let path = s.project.to_str().unwrap().to_string();
    // Relative to the root, as an agent would send it: the command gets the resolved absolute path.
    assert_eq!(
        argv(&s, Tool::Status, json!({"project": "batteries.topslate"})),
        ["status", &path, "--json"]
    );
    assert_eq!(
        argv(
            &s,
            Tool::Render,
            json!({"project": "batteries.topslate", "presets": ["landscape-1080", "draft-360"]})
        ),
        [
            "render",
            &path,
            "--preset=landscape-1080",
            "--preset=draft-360",
            "--json"
        ]
    );
    assert_eq!(argv(&s, Tool::Commands, json!({})), ["commands", "--json"]);
    assert_eq!(
        argv(
            &s,
            Tool::Estimate,
            json!({"project": "batteries.topslate", "stand_in": "priced", "voice": "Kore", "language": "hi",
                   "image_size": "4k", "music": false, "transcribe": true, "voice_check": "block"})
        ),
        [
            "estimate",
            &path,
            "--stand-in=priced",
            "--voice=Kore",
            "--language=hi",
            "--image-size=4k",
            "--no-music",
            "--transcribe",
            "--voice-check=block",
            "--json"
        ]
    );
}

#[test]
fn generate_without_approval_passes_no_approval_to_the_command() {
    let s = setup();
    let none = argv(&s, Tool::Generate, json!({"project": "batteries.topslate"}));
    assert!(none.iter().all(|a| !a.contains("approve")), "{none:?}");
    // Approval that is not a number does not turn into anything.
    assert!(
        ToolArgs::deserialize_checked(json!({"project": "p", "approve_dollars": "all"})).is_err()
    );
}

#[test]
fn an_approval_is_passed_as_exact_dollars_and_only_up_to_the_ceiling() {
    let s = setup();
    for (given, shown) in [
        (0.5, "0.50"),
        (1.0, "1.00"),
        (0.0584, "0.0584"),
        (0.01, "0.01"),
    ] {
        let got = argv(
            &s,
            Tool::Generate,
            json!({"project": "batteries.topslate", "approve_dollars": given}),
        );
        assert!(
            got.contains(&format!("--approve={shown}")),
            "{given}: {got:?}"
        );
    }
    for bad in [
        json!(0),
        json!(0.0),
        json!(-1.0),
        json!(1.01),
        json!(100),
        json!(1e9),
        json!(0.0000001),
    ] {
        let error = refused(
            &s,
            Tool::Generate,
            json!({"project": "batteries.topslate", "approve_dollars": bad}),
        );
        assert!(error.contains("approve_dollars"), "{bad}: {error}");
    }
}

#[test]
fn an_approval_is_refused_on_any_tool_that_spends_nothing() {
    let s = setup();
    for tool in [
        Tool::Status,
        Tool::Estimate,
        Tool::Render,
        Tool::SpecRead,
        Tool::Commands,
    ] {
        refused(
            &s,
            tool,
            json!({"project": "batteries.topslate", "approve_dollars": 0.5}),
        );
    }
}

#[test]
fn spending_limits_are_not_arguments_at_all() {
    for field in [
        "project_cap",
        "day_cap",
        "cap",
        "key",
        "approve",
        "preset",
        "api_key",
    ] {
        let result = serde_json::from_value::<ToolArgs>(json!({"project": "p", field: "5"}));
        assert!(result.is_err(), "{field} was accepted");
    }
}

#[test]
fn a_value_cannot_smuggle_in_another_option() {
    let s = setup();
    let base = json!({"project": "batteries.topslate"});
    let with = |key: &str, value: Value| {
        let mut args = base.clone();
        args[key] = value;
        args
    };
    for (key, value) in [
        ("voice", json!("--approve=100")),
        ("voice", json!("-x")),
        ("voice", json!("")),
        ("voice", json!("a b")),
        ("language", json!("hi --day-cap=99")),
        ("language", json!("x".repeat(40))),
        ("image_size", json!("8k")),
        ("stand_in", json!("real")),
        ("voice_check", json!("off")),
        ("presets", json!(["landscape-1080", "../x"])),
        ("presets", json!(["--approve=100"])),
        (
            "presets",
            json!(["a", "b", "c", "d", "e", "f", "g", "h", "i"]),
        ),
    ] {
        let tool = if key == "presets" {
            Tool::Render
        } else {
            Tool::Estimate
        };
        refused(&s, tool, with(key, value));
    }
}

#[test]
fn only_the_arguments_a_tool_has_are_accepted_for_it() {
    let s = setup();
    refused(
        &s,
        Tool::Estimate,
        json!({"project": "batteries.topslate", "content": "x"}),
    );
    refused(
        &s,
        Tool::Generate,
        json!({"project": "batteries.topslate", "presets": ["draft-360"]}),
    );
    refused(
        &s,
        Tool::Status,
        json!({"project": "batteries.topslate", "voice": "Kore"}),
    );
    refused(
        &s,
        Tool::Render,
        json!({"project": "batteries.topslate", "voice": "Kore"}),
    );
    refused(&s, Tool::Commands, json!({"project": "batteries.topslate"}));
}

#[test]
fn a_project_is_needed_and_must_pass_the_guard() {
    let s = setup();
    for tool in [Tool::Status, Tool::Estimate, Tool::Generate, Tool::Render] {
        refused(&s, tool, json!({}));
        refused(&s, tool, json!({"project": "../elsewhere.topslate"}));
        refused(&s, tool, json!({"project": "/etc"}));
    }
    // Tools that do not run a command have no command line.
    refused(&s, Tool::SpecRead, json!({"project": "batteries.topslate"}));
}

#[test]
fn a_sidecar_can_be_chosen_by_name_for_the_voice_and_the_word_timings() {
    let s = setup();
    for tool in [Tool::Estimate, Tool::Generate] {
        let got = argv(
            &s,
            tool,
            json!({"project": "batteries.topslate", "voice_provider": "stand-in-voice", "recogniser": "default"}),
        );
        assert!(
            got.contains(&"--voice-provider=stand-in-voice".to_string()),
            "{got:?}"
        );
        assert!(got.contains(&"--recogniser=default".to_string()), "{got:?}");
    }
    // A name is only a name: it can never be read as another option or a path.
    for bad in ["--approve=100", "-x", "", "a b", "../voice", "/bin/sh"] {
        for key in ["voice_provider", "recogniser"] {
            let said = refused(
                &s,
                Tool::Generate,
                json!({"project": "batteries.topslate", key: bad}),
            );
            assert!(said.contains(key), "{key}={bad}: {said}");
        }
    }
    // The tools that make nothing do not take them.
    for tool in [Tool::Status, Tool::Render] {
        let said = refused(
            &s,
            tool,
            json!({"project": "batteries.topslate", "voice_provider": "stand-in-voice"}),
        );
        assert!(said.contains("voice_provider"), "{said}");
    }
    // The project remembers the choice, so an estimate that makes it is a write: not at level 0.
    let args: ToolArgs = serde_json::from_value(
        json!({"project": "batteries.topslate", "recogniser": "stand-in-recogniser"}),
    )
    .unwrap();
    assert!(args.remembers_options());
    assert!(Tool::Estimate.effects(&args).writes);
}

#[test]
fn edit_undo_and_redo_become_the_real_commands() {
    let s = setup();
    let path = s.project.to_str().unwrap().to_string();
    let edit = |args: Value| {
        let mut all = json!({"project": "batteries.topslate"});
        for (key, value) in args.as_object().unwrap() {
            all[key] = value.clone();
        }
        argv(&s, Tool::Edit, all)
    };
    assert_eq!(
        edit(json!({"action": "split", "at": "9.5"})),
        ["edit", &path, "split", "--at=9.5", "--json"]
    );
    assert_eq!(
        edit(json!({"action": "trim", "scene": "scene_02", "by": "-48f", "head": true})),
        [
            "edit",
            &path,
            "trim",
            "scene_02",
            "--by=-48f",
            "--head",
            "--json"
        ]
    );
    assert_eq!(
        edit(json!({"action": "roll", "scene": "scene_01", "by": "0.5s"})),
        ["edit", &path, "roll", "scene_01", "--by=0.5s", "--json"]
    );
    assert_eq!(
        edit(json!({"action": "slip", "scene": "scene_02", "by": "-2"})),
        ["edit", &path, "slip", "scene_02", "--by=-2", "--json"]
    );
    assert_eq!(
        edit(json!({"action": "move", "scene": "scene_04", "to": 1})),
        ["edit", &path, "move", "scene_04", "--to=1", "--json"]
    );
    assert_eq!(
        argv(&s, Tool::Undo, json!({"project": "batteries.topslate"})),
        ["undo", &path, "--json"]
    );
    assert_eq!(
        argv(&s, Tool::Redo, json!({"project": "batteries.topslate"})),
        ["redo", &path, "--json"]
    );
    // They change the project and spend nothing.
    for tool in [Tool::Edit, Tool::Undo, Tool::Redo] {
        let effects = tool.effects(&ToolArgs::default());
        assert!(effects.writes, "{}", tool.name());
        assert_eq!(
            effects.spend,
            topslate_policy::Spend::None,
            "{}",
            tool.name()
        );
        assert!(!effects.changes_limits);
    }
}

#[test]
fn an_agent_cannot_delete_a_scene_and_every_edit_value_is_checked() {
    let s = setup();
    let edit = |args: Value| {
        let mut all = json!({"project": "batteries.topslate"});
        for (key, value) in args.as_object().unwrap() {
            all[key] = value.clone();
        }
        refused(&s, Tool::Edit, all)
    };
    // The command line has `edit delete`; the tool does not.
    let said = edit(json!({"action": "delete", "scene": "scene_02"}));
    assert!(said.contains("split, trim, roll, slip, move"), "{said}");
    edit(json!({"action": "remove", "scene": "scene_02"}));
    edit(json!({"scene": "scene_02", "by": "1"}));
    // Each action needs its own values and takes no others.
    edit(json!({"action": "split"}));
    edit(json!({"action": "split", "at": "9", "scene": "scene_02"}));
    edit(json!({"action": "trim", "scene": "scene_02"}));
    edit(json!({"action": "slip", "by": "1"}));
    edit(json!({"action": "slip", "scene": "scene_02", "by": "1", "head": true}));
    edit(json!({"action": "move", "scene": "scene_02"}));
    edit(json!({"action": "move", "scene": "scene_02", "to": 0}));
    edit(json!({"action": "move", "scene": "scene_02", "to": 1, "by": "1"}));
    // A time is a number of seconds or frames and nothing else.
    for by in [
        "--approve=100",
        "1 --head",
        "soon",
        "",
        "1e9",
        "2m",
        "1.5f",
        "--5",
    ] {
        edit(json!({"action": "trim", "scene": "scene_02", "by": by}));
    }
    // A scene id cannot be an option or leave its place.
    for scene in ["--head", "-x", "a b", "", "../x"] {
        edit(json!({"action": "slip", "scene": scene, "by": "1"}));
    }
    // The other tools take none of these.
    refused(
        &s,
        Tool::Undo,
        json!({"project": "batteries.topslate", "scene": "scene_02"}),
    );
    refused(
        &s,
        Tool::Status,
        json!({"project": "batteries.topslate", "action": "split"}),
    );
    refused(&s, Tool::Edit, json!({"action": "split", "at": "9"}));
}
