//! Your own voice recordings (`--voices FOLDER`), from the command line. The recordings here are
//! tones written by the stand-in sidecar: real sound files, no model, nothing spent.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use assert_cmd::Command;
use serde_json::Value;

const SPEC: &str = include_str!("../../topslate-spec/tests/fixtures/prototype.video.spec.md");

fn studio() -> Command {
    let mut command = assert_cmd::cargo::cargo_bin_cmd!("topslate");
    command
        .env(
            "TOPSLATE_FFMPEG_DIR",
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/ffmpeg/out/bin"),
        )
        .env("TOPSLATE_KEYCHAIN", "off")
        .timeout(Duration::from_secs(300));
    command
}

struct Work {
    _tmp: tempfile::TempDir,
    project: PathBuf,
    voices: PathBuf,
}

fn work() -> Work {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().canonicalize().unwrap();
    let spec = dir.join("batteries.video.spec.md");
    fs::write(&spec, SPEC).unwrap();
    let project = dir.join("batteries.topslate");
    let made = studio()
        .args([
            "new",
            project.to_str().unwrap(),
            "--spec",
            spec.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    let voices = dir.join("voices");
    fs::create_dir_all(&voices).unwrap();
    Work {
        _tmp: tmp,
        project,
        voices,
    }
}

/// Writes recordings into the voices folder: each is a tone 0.4 s long for every word given.
fn record(w: &Work, files: &[(&str, usize)]) {
    let mut requests = String::from("{\"op\":\"hello\",\"protocol\":1}\n");
    for (name, words) in files {
        let text = vec!["word"; *words].join(" ");
        requests.push_str(
            &serde_json::json!({"op": "speech", "text": text, "out": w.voices.join(name)})
                .to_string(),
        );
        requests.push('\n');
    }
    let output = studio()
        .args(["sidecar", "stand-in", "speech"])
        .write_stdin(requests)
        .output()
        .unwrap();
    assert!(output.status.success());
    for (name, _) in files {
        assert!(w.voices.join(name).is_file(), "{name} was not recorded");
    }
}

/// One recording for each of the four scenes, by id, by number, by title, and by number and a name.
const FOUR: [(&str, usize); 4] = [
    ("scene_01.wav", 5),
    ("2.wav", 6),
    ("03-isostatic-chassis-stack-pressure.wav", 4),
    ("04-ending.wav", 5),
];

fn run(w: &Work, command: &str, extra: &[&str]) -> std::process::Output {
    studio()
        .arg(command)
        .arg(&w.project)
        .args(extra)
        .output()
        .unwrap()
}

fn json(output: &std::process::Output) -> Value {
    serde_json::from_slice(&output.stdout).unwrap_or_else(|e| {
        panic!(
            "not JSON ({e}): {} / {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    })
}

fn line(estimate: &Value, kind: &str, field: &str) -> i64 {
    estimate["lines"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["kind"] == kind)
        .map_or(0, |l| l[field].as_i64().unwrap())
}

#[test]
fn a_video_is_made_with_your_own_recordings_and_the_voices_cost_nothing() {
    let w = work();
    record(&w, &FOUR);
    let voices = w.voices.to_str().unwrap();
    let cloud = json(&run(&w, "estimate", &["--stand-in=priced", "--json"]));
    assert!(line(&cloud, "speech", "cost") > 0);
    let own = json(&run(
        &w,
        "estimate",
        &["--stand-in=priced", "--json", "--voices", voices],
    ));
    assert_eq!(line(&own, "speech", "cost"), 0, "{own}");
    assert_eq!(line(&own, "speech", "count"), 4, "{own}");
    assert_eq!(line(&own, "image", "cost"), line(&cloud, "image", "cost"));

    let made = run(
        &w,
        "run",
        &[
            "--stand-in",
            "--voices",
            voices,
            "--preset",
            "draft-360",
            "--json",
        ],
    );
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    let report = json(&made);
    assert!(
        report["generate"]["failed"].as_array().unwrap().is_empty(),
        "{report}"
    );
    let render = &report["renders"][0];
    assert!(
        render["checks"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| c["passed"] == true),
        "{render}"
    );
    let logs: String = fs::read_dir(w.project.join("logs"))
        .unwrap()
        .filter_map(|e| fs::read_to_string(e.unwrap().path()).ok())
        .collect();
    assert!(logs.contains("own-voices"), "{logs}");

    // A scene lasts as long as its recording (plus the pause after it): 20 words of 0.4 s and four
    // pauses of 0.3 s.
    let status = json(
        &studio()
            .arg("status")
            .arg(&w.project)
            .arg("--json")
            .output()
            .unwrap(),
    );
    // Time is counted in flicks: 705,600,000 to the second. Each scene ends on a whole frame.
    let seconds = status["duration"].as_i64().unwrap() as f64 / 705_600_000.0;
    assert!((9.2..9.4).contains(&seconds), "{seconds} s");

    // The same folder again: nothing to make. A recording replaced: that folder's voices are new.
    let again = json(&run(
        &w,
        "estimate",
        &["--stand-in", "--json", "--voices", voices],
    ));
    assert_eq!(line(&again, "speech", "count"), 0, "{again}");
    fs::remove_file(w.voices.join("2.wav")).unwrap();
    record(&w, &[("2.wav", 3)]);
    let changed = json(&run(
        &w,
        "estimate",
        &["--stand-in", "--json", "--voices", voices],
    ));
    assert!(line(&changed, "speech", "count") > 0, "{changed}");
}

#[test]
fn a_folder_that_does_not_fit_the_script_stops_the_command_before_anything_is_made() {
    let w = work();
    record(&w, &FOUR[..3]);
    let voices = w.voices.to_str().unwrap();
    let stopped = run(
        &w,
        "generate",
        &["--stand-in=priced", "--approve", "1.00", "--voices", voices],
    );
    assert_eq!(stopped.status.code(), Some(1));
    let said = String::from_utf8_lossy(&stopped.stderr).to_string();
    assert!(
        said.contains("scene_04") && said.contains("no recording"),
        "{said}"
    );
    assert!(said.contains("Nothing was spent"), "{said}");
    assert_eq!(
        fs::read_dir(w.project.join("media")).map_or(0, |d| d.count()),
        0
    );

    // Recordings and a voice sidecar are two answers to one question.
    let both = run(
        &w,
        "estimate",
        &[
            "--stand-in",
            "--voices",
            voices,
            "--voice-provider",
            "stand-in-voice",
        ],
    );
    assert_eq!(both.status.code(), Some(2));
}
