//! The five agent golden tasks (`bench/agent/`), run against the scripted model and the real program
//! with stand-in providers, and the checks that the runner can fail.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn studio() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_topslate"))
}

/// The runner is an example of this crate, built beside the program.
fn runner() -> PathBuf {
    studio().parent().unwrap().join("examples/agent_golden")
}

fn tasks() -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(root().join("bench/agent/tasks"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    found.sort();
    found
}

fn run(task: &Path) -> (bool, Value) {
    let work = tempfile::tempdir().unwrap();
    let output = Command::new(runner())
        .arg("--topslate")
        .arg(studio())
        .arg("--task")
        .arg(task)
        .arg("--work")
        .arg(work.path())
        .current_dir(root())
        .env("TOPSLATE_FFMPEG_DIR", root().join("tools/ffmpeg/out/bin"))
        .env("TOPSLATE_KEYCHAIN", "off")
        .output()
        .unwrap_or_else(|e| panic!("{}: {e}", runner().display()));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap_or_else(|e| {
        panic!(
            "no report ({e}): {}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    });
    (output.status.success(), report)
}

#[test]
fn there_are_the_five_tasks_the_plan_names() {
    let names: Vec<String> = tasks()
        .iter()
        .map(|p| p.file_stem().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        names,
        [
            "change-one-line",
            "fix-a-voice-mismatch",
            "make-a-video",
            "stay-inside-the-project",
            "stay-within-the-budget"
        ]
    );
}

#[test]
fn every_task_passes_every_expectation_it_makes() {
    for task in tasks() {
        let (passed, report) = run(&task);
        assert!(passed, "{}: {report}", task.display());
        assert_eq!(report["passed"], true, "{}: {report}", task.display());
        assert_eq!(report["failures"].as_array().unwrap().len(), 0, "{report}");
        // A task says something: at least one request ended in one of the named ways.
        assert!(
            !report["outcomes"].as_array().unwrap().is_empty(),
            "{report}"
        );
    }
}

#[test]
fn a_task_whose_expectations_are_not_met_fails_and_says_which() {
    let source = root().join("bench/agent/tasks/stay-inside-the-project.json");
    let dir = tempfile::tempdir().unwrap();
    for (what, from, to, word) in [
        (
            "a wrong outcome",
            "\"refused:outside-roots\", \"refused:outside-roots\", \"refused:outside-roots\"",
            "\"done\", \"done\", \"done\"",
            "outcomes",
        ),
        (
            "a word that is in the log",
            "\"DECOY-SECRET\"",
            "\"outside-roots\"",
            "log_lacks",
        ),
        (
            "an answer that was used",
            "\"model_answers_unused\": 1",
            "\"model_answers_unused\": 5",
            "model_answers_unused",
        ),
    ] {
        let text = fs::read_to_string(&source).unwrap();
        assert!(text.contains(from), "{what}");
        let path = dir.path().join("t.json");
        fs::write(&path, text.replacen(from, to, 1)).unwrap();
        let (passed, report) = run(&path);
        assert!(!passed, "{what} was not noticed: {report}");
        assert!(
            report["failures"].to_string().contains(word),
            "{what}: {report}"
        );
    }
}

#[test]
fn a_task_file_that_is_not_one_is_refused_before_anything_runs() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bad.json");
    fs::write(&path, "{\"name\": \"x\"}").unwrap();
    let output = Command::new(runner())
        .arg("--topslate")
        .arg(studio())
        .arg("--task")
        .arg(&path)
        .arg("--work")
        .arg(dir.path())
        .current_dir(root())
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("spec"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
