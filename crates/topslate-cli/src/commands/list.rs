//! `topslate commands`: every command and its options, read from the same definitions the
//! program parses with, so the list cannot drift from the real command line.

use clap::{Arg, ArgAction, Command as Clap, CommandFactory};
use serde_json::{Value, json};

use topslate_policy::{Effects, Spend, declared, describe_effects};

use crate::args::Cli;
use crate::output::{Failure, print_json};

/// The list as JSON: the program, its global options and every command, nested.
pub fn describe() -> Value {
    let mut program = Cli::command();
    // Builds the program as parsing sees it: options marked global reach every command.
    program.build();
    json!({
        "program": program.get_name(),
        "version": program.get_version().unwrap_or(""),
        "about": text(program.get_about()),
        "global_options": program
            .get_arguments()
            .filter(|a| listed(a) && a.is_global_set())
            .map(argument)
            .collect::<Vec<_>>(),
        "commands": commands(&program, ""),
    })
}

fn commands(parent: &Clap, prefix: &str) -> Vec<Value> {
    parent
        .get_subcommands()
        .filter(|c| c.get_name() != "help")
        .map(|command| {
            let path = format!("{prefix}{}", command.get_name());
            let mut entry = json!({
                "name": command.get_name(),
                "about": text(command.get_about()),
                "description": text(command.get_long_about().or(command.get_about())),
                "arguments": command
                    .get_arguments()
                    .filter(|a| listed(a) && !a.is_global_set())
                    .map(argument)
                    .collect::<Vec<_>>(),
                "subcommands": commands(command, &format!("{path} ")),
            });
            // What a command does, declared once in `topslate-policy`; a command that only groups
            // others has no effects of its own.
            if command.get_subcommands().all(|s| s.get_name() == "help")
                && let Some(effects) = declared(&path)
            {
                entry["effects"] = effects_json(&effects);
            }
            entry
        })
        .collect()
}

/// The built-in help and version options are not part of the list.
fn listed(arg: &Arg) -> bool {
    !matches!(arg.get_id().as_str(), "help" | "version")
}

fn effects_json(effects: &Effects) -> Value {
    json!({
        "reads": effects.reads,
        "writes": effects.writes,
        "spend": match effects.spend {
            Spend::None => "none",
            Spend::Unknown => "unknown",
            Spend::Known(_) => "known",
        },
        "publishes": effects.publish.is_some(),
        "changes_limits": effects.changes_limits,
        "summary": describe_effects(effects),
    })
}

fn text(styled: Option<&clap::builder::StyledStr>) -> String {
    styled.map(|s| s.to_string()).unwrap_or_default()
}

fn argument(arg: &Arg) -> Value {
    let takes_value = !matches!(
        arg.get_action(),
        ArgAction::SetTrue
            | ArgAction::SetFalse
            | ArgAction::Count
            | ArgAction::Help
            | ArgAction::Version
    );
    let kind = if arg.is_positional() {
        "positional"
    } else if takes_value {
        "option"
    } else {
        "flag"
    };
    let value_names: Vec<String> = match arg.get_value_names() {
        Some(names) => names.iter().map(|n| n.to_string()).collect(),
        None if takes_value => vec![arg.get_id().as_str().to_uppercase()],
        None => Vec::new(),
    };
    let possible: Vec<String> = arg
        .get_possible_values()
        .iter()
        .chain(
            arg.get_value_parser()
                .possible_values()
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .iter(),
        )
        .filter(|v| !v.is_hide_set())
        .map(|v| v.get_name().to_string())
        .collect();
    let mut seen = Vec::new();
    for name in possible {
        if !seen.contains(&name) {
            seen.push(name);
        }
    }
    json!({
        "name": arg.get_id().as_str(),
        "kind": kind,
        "long": arg.get_long(),
        "short": arg.get_short().map(String::from),
        "help": text(arg.get_long_help().or(arg.get_help())),
        "required": arg.is_required_set(),
        "takes_value": takes_value,
        // `--stand-in` may be given with no value (it then means `free`).
        "value_optional": takes_value && arg.get_num_args().is_some_and(|n| n.min_values() == 0),
        "repeatable": matches!(arg.get_action(), ArgAction::Append | ArgAction::Count),
        "value_names": value_names,
        "possible_values": seen,
        "default": arg
            .get_default_values()
            .iter()
            .map(|v| v.to_string_lossy().into_owned())
            .collect::<Vec<_>>(),
    })
}

pub fn run(json: bool) -> Result<(), Failure> {
    let list = describe();
    if json {
        print_json(&list);
        return Ok(());
    }
    println!(
        "{} {}: {}",
        list["program"].as_str().unwrap_or(""),
        list["version"].as_str().unwrap_or(""),
        list["about"].as_str().unwrap_or("")
    );
    print_text(list["commands"].as_array().map_or(&[][..], |v| v), "");
    println!("\nAdd --json to see every option of every command as JSON.");
    Ok(())
}

fn print_text(commands: &[Value], prefix: &str) {
    for command in commands {
        let name = command["name"].as_str().unwrap_or("");
        println!(
            "{prefix}{name:<12} {}",
            command["about"]
                .as_str()
                .unwrap_or("")
                .lines()
                .next()
                .unwrap_or("")
        );
        let nested = command["subcommands"].as_array().map_or(&[][..], |v| v);
        print_text(nested, &format!("{prefix}  "));
    }
}
