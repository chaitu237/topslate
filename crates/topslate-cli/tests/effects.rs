//! Every command declares what it does, once, and the list of commands and the tools an agent is
//! given are made from that declaration.

use std::path::{Path, PathBuf};
use std::time::Duration;

use assert_cmd::Command;
use serde_json::{Value, json};
use topslate_policy::{declared, declared_commands, describe_effects};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn studio() -> Command {
    let mut command = assert_cmd::cargo::cargo_bin_cmd!("topslate");
    command
        .env("TOPSLATE_FFMPEG_DIR", root().join("tools/ffmpeg/out/bin"))
        .env("TOPSLATE_KEYCHAIN", "off")
        .timeout(Duration::from_secs(60));
    command
}

fn list() -> Value {
    let output = studio().args(["commands", "--json"]).output().unwrap();
    serde_json::from_slice(&output.stdout).unwrap()
}

/// Every command that can be run (not one that only groups others), with its path.
fn runnable(commands: &Value, prefix: &str, found: &mut Vec<(String, Value)>) {
    for command in commands.as_array().into_iter().flatten() {
        let path = format!("{prefix}{}", command["name"].as_str().unwrap());
        let subs = &command["subcommands"];
        if subs.as_array().is_none_or(|s| s.is_empty()) {
            found.push((path, command.clone()));
        } else {
            runnable(subs, &format!("{path} "), found);
        }
    }
}

fn leaves() -> Vec<(String, Value)> {
    let mut found = Vec::new();
    runnable(&list()["commands"], "", &mut found);
    found
}

#[test]
fn no_command_lacks_an_effects_declaration_and_no_declaration_is_left_over() {
    let found = leaves();
    assert!(found.len() >= 14, "{}", found.len());
    for (path, command) in &found {
        let effects = &command["effects"];
        assert!(
            effects.is_object(),
            "`{path}` has no effects in `topslate commands --json`"
        );
        for key in [
            "reads",
            "writes",
            "spend",
            "publishes",
            "changes_limits",
            "summary",
        ] {
            assert!(effects.get(key).is_some(), "`{path}`: {key} is missing");
        }
        assert!(declared(path).is_some(), "`{path}` is not declared");
        assert_eq!(
            effects["summary"].as_str().unwrap(),
            describe_effects(&declared(path).unwrap()),
            "`{path}`"
        );
    }
    let paths: Vec<&str> = found.iter().map(|(p, _)| p.as_str()).collect();
    for name in declared_commands() {
        assert!(
            paths.contains(&name),
            "`{name}` is declared but is not a command"
        );
    }
}

#[test]
fn the_list_says_which_commands_spend_and_which_only_look() {
    let by_path: std::collections::HashMap<String, Value> = leaves().into_iter().collect();
    for spender in ["research", "generate", "run"] {
        assert_eq!(by_path[spender]["effects"]["spend"], "unknown", "{spender}");
    }
    for looker in ["status", "estimate", "commands", "spec check", "doctor"] {
        assert_eq!(by_path[looker]["effects"]["spend"], "none", "{looker}");
        assert_eq!(by_path[looker]["effects"]["writes"], false, "{looker}");
    }
    assert_eq!(by_path["key set"]["effects"]["changes_limits"], true);
}

/// A tool's argument name, and the option of the command it stands for.
fn option_of(argument: &str) -> Option<&'static str> {
    match argument {
        // Not options of the command: the project is its first argument, the spec tools have no
        // command, and these are named differently or are two options.
        "project" | "content" => None,
        // `edit`: the action is the subcommand and the scene is its first argument.
        "action" | "scene" => None,
        "at" => Some("at"),
        "by" => Some("by"),
        "head" => Some("head"),
        "to" => Some("to"),
        "approve_dollars" => Some("approve"),
        "presets" => Some("preset"),
        "music" => Some("music"),
        "transcribe" => Some("transcribe"),
        "stand_in" => Some("stand-in"),
        "image_size" => Some("image-size"),
        "voice_check" => Some("voice-check"),
        "voice" => Some("voice"),
        "language" => Some("language"),
        "voice_provider" => Some("voice-provider"),
        "recogniser" => Some("recogniser"),
        other => panic!("a tool argument `{other}` this test does not know"),
    }
}

#[test]
fn a_tool_only_names_options_its_command_really_has_and_says_what_the_command_does() {
    use topslate_mcp::Tool;
    let by_path: std::collections::HashMap<String, Value> = leaves().into_iter().collect();
    for tool in Tool::ALL {
        if !tool.runs_command() {
            continue;
        }
        // `edit` stands for one command per action; every action it offers must be a real
        // command, and its options are theirs together.
        let paths: Vec<String> = if tool == Tool::Edit {
            ["split", "trim", "roll", "slip", "move"]
                .iter()
                .map(|action| format!("edit {action}"))
                .collect()
        } else {
            vec![tool.name().to_string()]
        };
        let options: Vec<&str> = paths
            .iter()
            .flat_map(|path| {
                by_path
                    .get(path)
                    .unwrap_or_else(|| panic!("there is no command `topslate {path}`"))["arguments"]
                    .as_array()
                    .unwrap()
            })
            .filter_map(|a| a["long"].as_str())
            .collect();
        for argument in tool.allowed() {
            let Some(option) = option_of(argument) else {
                continue;
            };
            let real = options.contains(&option)
                || (option == "music" && options.contains(&"no-music"))
                || (option == "transcribe" && options.contains(&"no-transcribe"));
            assert!(
                real,
                "tool `{}` has `{argument}`, but `topslate {}` has no `--{option}`",
                tool.name(),
                tool.name()
            );
        }
    }
}

#[test]
fn what_a_tool_may_do_is_what_its_command_declares() {
    use topslate_mcp::{Tool, ToolArgs};
    let none = ToolArgs::default();
    for tool in [
        Tool::Status,
        Tool::Generate,
        Tool::Render,
        Tool::Commands,
        Tool::Undo,
        Tool::Redo,
    ] {
        assert_eq!(
            Some(tool.effects(&none)),
            declared(tool.name()),
            "{}",
            tool.name()
        );
    }
    // Each action of `edit` does what its own command declares.
    for action in ["split", "trim", "roll", "slip", "move"] {
        let args: ToolArgs = serde_json::from_value(json!({"action": action})).unwrap();
        assert_eq!(
            Some(Tool::Edit.effects(&args)),
            declared(&format!("edit {action}")),
            "edit {action}"
        );
    }
    // An estimate reads; given an option the project remembers, it also writes.
    assert_eq!(Some(Tool::Estimate.effects(&none)), declared("estimate"));
    let with_voice: ToolArgs = serde_json::from_value(json!({"voice": "Kore"})).unwrap();
    assert!(Tool::Estimate.effects(&with_voice).writes);
}
