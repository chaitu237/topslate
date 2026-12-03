//! The files other people's agents read (`skill/`) must say only what the program really does:
//! every command and option they name is checked against `topslate commands --json`.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

fn skill_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skill")
}

fn read(name: &str) -> String {
    fs::read_to_string(skill_dir().join(name)).unwrap_or_else(|e| panic!("skill/{name}: {e}"))
}

fn list() -> Value {
    let out = assert_cmd::cargo::cargo_bin_cmd!("topslate")
        .args(["commands", "--json"])
        .output()
        .unwrap();
    assert!(out.status.success());
    serde_json::from_slice(&out.stdout).unwrap()
}

/// The options (long names) of a command, found by walking down its subcommands.
fn options_of(list: &Value, words: &[&str]) -> Option<BTreeSet<String>> {
    let mut commands = list["commands"].as_array()?;
    let mut found: Option<&Value> = None;
    for word in words {
        found = commands.iter().find(|c| c["name"] == *word);
        commands = found?["subcommands"].as_array()?;
    }
    let found = found?;
    Some(
        found["arguments"]
            .as_array()?
            .iter()
            .filter_map(|a| a["long"].as_str().map(String::from))
            .collect(),
    )
}

/// Every `code span` in the text that starts with `topslate `.
fn program_spans(text: &str) -> Vec<String> {
    text.split('`')
        .enumerate()
        .filter(|(i, _)| i % 2 == 1)
        .map(|(_, span)| span.trim().to_string())
        .filter(|span| span.starts_with("topslate "))
        .collect()
}

#[test]
fn every_command_and_option_the_skill_files_name_is_real() {
    let list = list();
    let globals: BTreeSet<String> = list["global_options"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["long"].as_str().unwrap().to_string())
        .collect();
    for file in ["SKILL.md", "AGENTS.md"] {
        let text = read(file);
        let spans = program_spans(&text);
        assert!(
            spans.len() >= 8,
            "{file} names too few commands ({})",
            spans.len()
        );
        for span in spans {
            let mut words = span.split_whitespace().skip(1).peekable();
            let mut path = Vec::new();
            // The command, and a subcommand when the command has them (`topslate key test gemini`).
            while let Some(word) = words.peek() {
                if word.starts_with('-') || word.starts_with('<') {
                    break;
                }
                let mut tried = path.clone();
                tried.push(*word);
                if options_of(&list, &tried).is_some() {
                    path = tried;
                    words.next();
                } else {
                    break;
                }
            }
            assert!(
                !path.is_empty(),
                "{file}: `{span}` does not start with a real command"
            );
            let options = options_of(&list, &path).unwrap();
            for word in words {
                if let Some(flag) = word.strip_prefix("--") {
                    let flag = flag.split('=').next().unwrap();
                    assert!(
                        options.contains(flag) || globals.contains(flag),
                        "{file}: `{span}` uses --{flag}, which `topslate {}` does not have",
                        path.join(" ")
                    );
                }
            }
        }
    }
}

#[test]
fn the_skill_files_carry_the_spending_rule_and_the_six_commands() {
    let skill = read("SKILL.md");
    assert!(
        skill.starts_with("---\nname: topslate\n"),
        "SKILL.md needs its name and description at the top"
    );
    assert!(skill.contains("\ndescription: "));
    let agents = read("AGENTS.md");
    for (file, text) in [("SKILL.md", &skill), ("AGENTS.md", &agents)] {
        let lower = text.to_lowercase();
        assert!(
            lower.contains("never") && lower.contains("--approve"),
            "{file}: the rule on --approve is missing"
        );
        assert!(
            lower.contains("ask the user"),
            "{file}: it must say to ask the user before spending"
        );
        assert!(
            lower.contains("estimate") && lower.contains("--stand-in"),
            "{file}"
        );
        assert!(
            !text.contains("TODO") && !text.contains("TBD"),
            "{file} is unfinished"
        );
        for command in [
            "research", "estimate", "generate", "render", "run", "status",
        ] {
            assert!(
                text.contains(&format!("`topslate {command}")),
                "{file} does not show `topslate {command}`"
            );
        }
    }
    // Nothing here may point at a place only this repository's own agents use.
    assert!(!skill.contains("scripts/plan.sh") && !agents.contains("PROGRESS.md"));
}
