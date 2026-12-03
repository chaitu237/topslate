//! The reference pages that are generated, not written: the command reference from the program's own
//! command definitions, and "what things cost" from `data/` and a real estimate. A page that no longer
//! matches what the program says fails here. To rewrite them after a change:
//! `UPDATE_DOCS=1 cargo test -p topslate-cli --test docs`.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use assert_cmd::Command;
use serde_json::Value;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn studio() -> Command {
    let mut command = assert_cmd::cargo::cargo_bin_cmd!("topslate");
    command
        .env("TOPSLATE_FFMPEG_DIR", root().join("tools/ffmpeg/out/bin"))
        .env("TOPSLATE_KEYCHAIN", "off")
        .timeout(Duration::from_secs(120));
    command
}

fn json_of(args: &[&str]) -> Value {
    let output = studio().args(args).output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

/// Compares `text` with the file, or rewrites the file when asked to.
fn same_as_file(relative: &str, text: &str) {
    let path = root().join(relative);
    if std::env::var("UPDATE_DOCS").is_ok_and(|v| v == "1") {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        return;
    }
    let on_disk = fs::read_to_string(&path).unwrap_or_default();
    assert!(
        on_disk == text,
        "{relative} is out of date. Run: UPDATE_DOCS=1 cargo test -p topslate-cli --test docs"
    );
}

fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace('\n', " ")
}

fn argument_row(a: &Value) -> String {
    let name = match (a["long"].as_str(), a["short"].as_str()) {
        (Some(long), Some(short)) => format!("`-{short}`, `--{long}`"),
        (Some(long), None) => format!("`--{long}`"),
        (None, _) => format!("`{}`", a["name"].as_str().unwrap_or("")),
    };
    let list = |key: &str| -> Vec<String> {
        a[key]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(String::from))
            .collect()
    };
    let value = if a["takes_value"] == true {
        let names = list("value_names").join(" ");
        if a["value_optional"] == true {
            format!("`[{names}]`")
        } else {
            format!("`{names}`")
        }
    } else {
        "none".to_string()
    };
    let default = list("default");
    let mut help = a["help"].as_str().unwrap_or("").to_string();
    if !help.is_empty() && !help.ends_with('.') {
        help.push('.');
    }
    let possible = list("possible_values");
    if !possible.is_empty() && a["takes_value"] == true {
        write!(help, " One of: {}.", possible.join(", ")).unwrap();
    }
    format!(
        "| {name} | {value} | {} | {} | {} |\n",
        if a["required"] == true { "yes" } else { "no" },
        if default.is_empty() {
            String::new()
        } else {
            format!("`{}`", default.join(" "))
        },
        cell(&help)
    )
}

fn command_section(out: &mut String, path: &str, command: &Value, depth: usize) {
    let heading = "#".repeat(depth);
    writeln!(out, "{heading} `{path}`\n").unwrap();
    let about = command["about"].as_str().unwrap_or("");
    if !about.is_empty() {
        writeln!(out, "{about}.\n").unwrap();
    }
    if let Some(summary) = command["effects"]["summary"].as_str() {
        writeln!(out, "**Effects:** {summary}\n").unwrap();
    }
    let arguments = command["arguments"].as_array().cloned().unwrap_or_default();
    if !arguments.is_empty() {
        out.push_str(
            "| Argument | Value | Required | Default | What it does |\n|---|---|---|---|---|\n",
        );
        for a in &arguments {
            out.push_str(&argument_row(a));
        }
        out.push('\n');
    }
    for sub in command["subcommands"].as_array().into_iter().flatten() {
        let name = sub["name"].as_str().unwrap_or("");
        command_section(out, &format!("{path} {name}"), sub, depth + 1);
    }
}

fn command_reference() -> String {
    let all = json_of(&["commands", "--json"]);
    let mut out = String::new();
    out.push_str("# Command reference\n\n");
    out.push_str("*Generated from the program's own command definitions by `crates/topslate-cli/tests/docs.rs`; do not edit by hand. The same list, as data, is `topslate commands --json`.*\n\n");
    writeln!(
        out,
        "`{}` {}: {}\n",
        all["program"].as_str().unwrap_or(""),
        all["version"].as_str().unwrap_or(""),
        all["about"]
            .as_str()
            .unwrap_or("")
            .trim_end_matches('.')
            .to_string()
            + "."
    )
    .unwrap();
    out.push_str("Add `--json` to any command to get one JSON value on standard output (messages and progress go to standard error either way). Exit codes: 0 done; 1 it was tried and did not work; 2 something you typed or pointed at is wrong; 3 it would spend money that has not been approved; 4 the project cannot be rendered yet; 130 you stopped it.\n\n");
    out.push_str("## Options that work with every command\n\n");
    out.push_str(
        "| Argument | Value | Required | Default | What it does |\n|---|---|---|---|---|\n",
    );
    for a in all["global_options"].as_array().into_iter().flatten() {
        out.push_str(&argument_row(a));
    }
    out.push_str("\n## Commands\n\n");
    for command in all["commands"].as_array().into_iter().flatten() {
        let name = command["name"].as_str().unwrap_or("");
        let program = all["program"].as_str().unwrap_or("");
        command_section(&mut out, &format!("{program} {name}"), command, 3);
    }
    out
}

fn dollars(micros: i64) -> String {
    // Four places, trailing zeros kept to two: the same way the program writes money.
    let text = format!("{}.{:06}", micros / 1_000_000, micros % 1_000_000);
    let trimmed = text.trim_end_matches('0');
    let (whole, fraction) = trimmed.split_once('.').unwrap_or((trimmed, ""));
    format!("${whole}.{:0<2}", fraction)
}

fn costs() -> String {
    let data = topslate_data::load().unwrap();
    let file = &data.gemini;
    let micros = |m: topslate_core::Micros| dollars(m.0);
    let mut out = String::new();
    out.push_str("# What things cost\n\n");
    out.push_str("*Generated by `crates/topslate-cli/tests/docs.rs` from `data/providers/` and from a real `topslate estimate`; do not edit by hand. Prices are US dollars.*\n\n");
    out.push_str("An estimate is never lower than what a call can cost: fractions round up, and where a price is announced to rise, the higher price is used. `topslate estimate` is free and says what remains to be paid for; `topslate generate` and `topslate run` stop and show the price unless you add `--approve DOLLARS`.\n\n");
    writeln!(out, "## Gemini (prices read on {})\n", file.read_on).unwrap();
    out.push_str("| What | Model | Price |\n|---|---|---|\n");
    writeln!(
        out,
        "| A picture, 1k / 2k / 4k | `{}` | {} / {} / {} each |",
        file.image.model,
        micros(file.image.price_1k),
        micros(file.image.price_2k),
        micros(file.image.price_4k)
    )
    .unwrap();
    writeln!(
        out,
        "| A voice | `{}` | {} for each started 10 seconds of speech |",
        file.speech.model,
        micros(file.speech.price_per_10s)
    )
    .unwrap();
    writeln!(
        out,
        "| Word timings for the captions | `{}` | {} for each started minute of speech |",
        file.transcribe.model,
        micros(file.transcribe.price_per_minute)
    )
    .unwrap();
    writeln!(
        out,
        "| A music track | `{}` | {} each |",
        file.music.model,
        micros(file.music.price_per_track)
    )
    .unwrap();
    writeln!(
        out,
        "| A web search during research | | {} each; research is estimated at 3 |",
        micros(file.grounding_per_request)
    )
    .unwrap();
    out.push_str("\nText (research and the script), per million tokens. Choose a model with `--text-model NAME`.\n\n");
    out.push_str("| Model | In | Out | Tokens the estimate assumes for research / the script |\n|---|---|---|---|\n");
    for model in std::iter::once(&file.text).chain(&file.text_alternatives) {
        writeln!(
            out,
            "| `{}`{} | {} | {} | {} / {} |",
            model.model,
            if model.model == file.text.model {
                " (usual)"
            } else {
                ""
            },
            micros(model.price_in_per_million),
            micros(model.price_out_per_million),
            model.research_output_tokens,
            model.script_output_tokens
        )
        .unwrap();
    }
    let claude = &data.anthropic;
    writeln!(
        out,
        "\n## Anthropic, for the AI agent (prices read on {})\n",
        claude.read_on
    )
    .unwrap();
    out.push_str("Per million tokens. Used only by the agent's model, and only when one is chosen; making a video never calls it. Where a price depends on the prompt, the higher one is shown.\n\n");
    out.push_str("| Model | In | Out |\n|---|---|---|\n");
    for model in &claude.models {
        writeln!(
            out,
            "| `{}` | {} | {} |",
            model.model,
            micros(model.price_in_per_million),
            micros(model.price_out_per_million)
        )
        .unwrap();
    }
    out.push_str("\n## Free routes\n\n");
    out.push_str("- `--stand-in` makes placeholder pictures and tones and costs nothing. `--stand-in=priced` also shows the real prices.\n");
    out.push_str("- `--pictures FOLDER` uses your own images and costs nothing.\n");
    out.push_str("- `--text-provider local` sends research and the script to a text server on your own computer and costs nothing; it cannot search the web, so research has no sources.\n");
    let compatible = data
        .compatible
        .profiles
        .iter()
        .map(|p| p.name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    writeln!(
        out,
        "\nText services other than Gemini are listed in `data/providers/openai-compatible.toml` (now: {compatible}); each has its own prices there.\n"
    )
    .unwrap();

    // The limits, as the program states them.
    let all = json_of(&["commands", "--json"]);
    let default_of = |command: &str, option: &str| -> String {
        all["commands"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"] == command)
            .and_then(|c| {
                c["arguments"]
                    .as_array()?
                    .iter()
                    .find(|a| a["long"] == option)
                    .and_then(|a| a["default"][0].as_str().map(String::from))
            })
            .unwrap_or_else(|| "not set".to_string())
    };
    out.push_str("## Limits\n\n");
    writeln!(
        out,
        "- A project may spend at most ${} (`--project-cap`) and one day's work at most ${} (`--day-cap`) in total, whatever you approve.",
        default_of("generate", "project-cap"),
        default_of("generate", "day-cap")
    )
    .unwrap();
    writeln!(
        out,
        "- An AI agent served by `topslate mcp` may approve at most ${} in one call (`--max-approve`).\n",
        default_of("mcp", "max-approve")
    )
    .unwrap();

    // A real estimate for the sample script, with stand-ins that show the prices.
    let dir = tempfile::tempdir().unwrap();
    let spec = dir.path().join("sample.video.spec.md");
    fs::copy(root().join("samples/batteries-80s.video.spec.md"), &spec).unwrap();
    let project = dir.path().join("sample.topslate");
    let made = studio()
        .args(["new"])
        .arg(&project)
        .arg("--spec")
        .arg(&spec)
        .output()
        .unwrap();
    assert!(made.status.success());
    let estimate = json_of(&[
        "estimate",
        project.to_str().unwrap(),
        "--stand-in=priced",
        "--json",
    ]);
    out.push_str("## A whole video\n\n");
    let status = json_of(&["status", project.to_str().unwrap(), "--json"]);
    writeln!(
        out,
        "The sample script `samples/batteries-80s.video.spec.md` has {} scenes and runs about {} seconds. `topslate estimate` for everything that has to be made, with the usual models:\n",
        status["scenes"],
        (status["duration"].as_f64().unwrap_or(0.0) / 705_600_000.0).round()
    )
    .unwrap();
    out.push_str("| Work | Count | Cost |\n|---|---|---|\n");
    for line in estimate["lines"].as_array().into_iter().flatten() {
        writeln!(
            out,
            "| {} | {} | {} |",
            line["kind"].as_str().unwrap_or(""),
            line["count"],
            dollars(line["cost"].as_i64().unwrap_or(0))
        )
        .unwrap();
    }
    writeln!(
        out,
        "| **total** | | **{}** |\n",
        dollars(estimate["total"].as_i64().unwrap_or(0))
    )
    .unwrap();
    out.push_str("Measured, not generated: the three real runs of this script on 2026-11-13 each billed `$0.7808`, equal to the estimate (`docs/phases/phase-b-exit.md`). A reworded line costs about `$0.06` to remake.\n\n");
    out.push_str("## What this page does not say\n\n");
    out.push_str("Prices change. Each price above carries the date it was read; the provider's own page is the authority. Other providers' prices are not here until they are added to `data/`.\n");
    out
}

#[test]
fn the_command_reference_matches_the_program() {
    same_as_file("docs/guide/commands.md", &command_reference());
}

#[test]
fn what_things_cost_matches_the_data_and_a_real_estimate() {
    same_as_file("docs/guide/what-things-cost.md", &costs());
}
