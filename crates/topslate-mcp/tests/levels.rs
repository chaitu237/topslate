//! What each autonomy level lets the tools do. The policy itself is tested in `topslate-policy`;
//! this checks that every tool declares what it does and that the server honours the answer.

use std::fs;
use std::path::PathBuf;

use serde_json::{Value, json};
use topslate_core::Micros;
use topslate_mcp::{Level, Roots, Tool, ToolArgs, check_policy, command_line_at};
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
    Setup {
        _tmp: tmp,
        roots: Roots::new(&[root]).unwrap(),
        project,
    }
}

fn args(value: Value) -> ToolArgs {
    serde_json::from_value(value).unwrap()
}

/// `None` when the tool is allowed to go ahead at this level; the refusal's text when not.
fn answer(s: &Setup, tool: Tool, level: Level, given: Value) -> Option<String> {
    let given = args(given);
    let checked = check_policy(tool, &given, level, ONE_DOLLAR);
    // Tools that run a command are checked with the command line too: the two must agree.
    if tool.runs_command() && tool != Tool::Commands {
        let line = command_line_at(tool, &given, &s.roots, ONE_DOLLAR, level);
        assert_eq!(
            checked.is_ok(),
            line.is_ok(),
            "{tool:?} at {level:?}: {checked:?} vs {line:?}"
        );
    }
    checked.err().map(|e| e.to_string())
}

#[test]
fn each_tool_is_allowed_or_refused_at_each_level_as_its_effects_say() {
    let s = setup();
    let project = json!({"project": "batteries.topslate"});
    let with_option = json!({"project": "batteries.topslate", "voice": "Kore"});
    let approved = json!({"project": "batteries.topslate", "approve_dollars": 0.5});
    let content = json!({"project": "batteries.topslate", "content": SPEC});
    // (tool, arguments, what the three levels say: true = goes ahead)
    let table: Vec<(Tool, Value, [bool; 3])> = vec![
        (Tool::Status, project.clone(), [true, true, true]),
        (Tool::SpecRead, project.clone(), [true, true, true]),
        (Tool::Commands, json!({}), [true, true, true]),
        // An estimate only reads, unless it is given an option the project would remember.
        (Tool::Estimate, project.clone(), [true, true, true]),
        (Tool::Estimate, with_option.clone(), [false, true, true]),
        (Tool::SpecWrite, content, [false, true, true]),
        (Tool::Render, project.clone(), [false, true, true]),
        (Tool::Generate, project.clone(), [false, false, true]),
        (Tool::Generate, approved, [false, false, true]),
        (Tool::Generate, with_option, [false, false, true]),
    ];
    for (tool, given, wanted) in table {
        for (level, want) in [Level::Advise, Level::Draft, Level::Make]
            .into_iter()
            .zip(wanted)
        {
            let got = answer(&s, tool, level, given.clone());
            assert_eq!(
                got.is_none(),
                want,
                "{tool:?} {given} at {level:?}: {got:?}"
            );
            if let Some(text) = got {
                // The agent is told which rule, and which level would allow it.
                assert!(
                    text.contains("level-too-low") && text.contains("needs level"),
                    "{text}"
                );
            }
        }
    }
}

#[test]
fn an_approval_above_the_ceiling_is_refused_by_the_policy_and_names_the_argument() {
    let s = setup();
    for amount in [1.01, 2.0, 100.0] {
        let text = answer(
            &s,
            Tool::Generate,
            Level::Make,
            json!({"project": "batteries.topslate", "approve_dollars": amount}),
        )
        .expect("refused");
        assert!(
            text.contains("approve_dollars")
                && text.contains("approval-above-ceiling")
                && text.contains("$1.00"),
            "{text}"
        );
    }
}

#[test]
fn a_project_outside_the_folders_is_still_refused_by_the_guard_at_every_level() {
    let s = setup();
    for level in [Level::Advise, Level::Draft, Level::Make] {
        for tool in [Tool::Status, Tool::Estimate, Tool::Render, Tool::Generate] {
            let given = args(json!({"project": "../elsewhere.topslate"}));
            assert!(
                command_line_at(tool, &given, &s.roots, ONE_DOLLAR, level).is_err(),
                "{tool:?} at {level:?}"
            );
        }
    }
    assert!(s.project.exists());
}

#[test]
fn what_a_tool_may_do_comes_from_the_command_it_runs_and_the_spec_tools_are_reads_and_writes() {
    use topslate_policy::declared;
    let none = ToolArgs::default();
    for tool in [Tool::Status, Tool::Generate, Tool::Render, Tool::Commands] {
        assert_eq!(
            Some(tool.effects(&none)),
            declared(tool.name()),
            "{}",
            tool.name()
        );
    }
    assert!(Tool::SpecRead.effects(&none).reads && !Tool::SpecRead.effects(&none).writes);
    assert!(Tool::SpecWrite.effects(&none).writes);
}
