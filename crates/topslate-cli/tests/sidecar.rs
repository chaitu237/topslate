//! Sidecars from the command line: the stand-in sidecar (this same program, run as a separate
//! process) as the voice and the recogniser of a real run. Nothing is spent and no model is used.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use assert_cmd::Command;
use serde_json::Value;

const SPEC: &str = include_str!("../../topslate-spec/tests/fixtures/prototype.video.spec.md");
const SIDECARS: [&str; 4] = [
    "--voice-provider",
    "stand-in-voice",
    "--recogniser",
    "stand-in-recogniser",
];

/// A sidecars folder of this test run's own. Starting a sidecar (`doctor` starts each one) writes its
/// script there, never into the person's `~/Library/Application Support/...`.
fn own_sidecars() -> &'static Path {
    static DIR: std::sync::OnceLock<tempfile::TempDir> = std::sync::OnceLock::new();
    DIR.get_or_init(|| tempfile::tempdir().unwrap()).path()
}

fn studio() -> Command {
    let mut command = assert_cmd::cargo::cargo_bin_cmd!("topslate");
    command
        .env(
            "TOPSLATE_FFMPEG_DIR",
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/ffmpeg/out/bin"),
        )
        .env("TOPSLATE_SIDECARS_DIR", own_sidecars())
        .env("TOPSLATE_KEYCHAIN", "off")
        .timeout(Duration::from_secs(300));
    command
}

struct Work {
    _tmp: tempfile::TempDir,
    project: PathBuf,
}

fn work() -> Work {
    let tmp = tempfile::tempdir().unwrap();
    let spec = tmp.path().join("batteries.video.spec.md");
    fs::write(&spec, SPEC).unwrap();
    let project = tmp.path().join("batteries.topslate");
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
    Work { _tmp: tmp, project }
}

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

/// The cost of one kind of work in an estimate, in millionths of a dollar; 0 when it is not listed.
fn cost(estimate: &Value, kind: &str) -> i64 {
    estimate["lines"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["kind"] == kind)
        .map_or(0, |l| l["cost"].as_i64().unwrap())
}

#[test]
fn a_run_with_stand_in_sidecars_makes_a_video_and_spends_nothing() {
    let w = work();
    // At real prices the cloud voice and recogniser cost money; the sidecars cost nothing.
    let cloud = json(&run(&w, "estimate", &["--stand-in=priced", "--json"]));
    assert!(
        cost(&cloud, "speech") > 0 && cost(&cloud, "transcribe") > 0,
        "{cloud}"
    );
    let local = json(&run(
        &w,
        "estimate",
        &[&["--stand-in=priced", "--json"][..], &SIDECARS[..]].concat(),
    ));
    assert_eq!(cost(&local, "speech"), 0, "{local}");
    assert_eq!(cost(&local, "transcribe"), 0, "{local}");
    assert_eq!(cost(&local, "image"), cost(&cloud, "image"));

    // The whole run, with the sidecars remembered from the estimate.
    let made = run(
        &w,
        "run",
        &["--stand-in", "--preset", "draft-360", "--json"],
    );
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    let report = json(&made);
    assert_eq!(report["generate"]["spent"], 0, "{report}");
    assert!(
        report["generate"]["failed"].as_array().unwrap().is_empty(),
        "{report}"
    );
    let videos: Vec<_> = fs::read_dir(w.project.join("renders"))
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().is_some_and(|x| x == "mp4"))
        .collect();
    assert_eq!(videos.len(), 1, "{report}");
    // The voices are the sidecar's: every call for speech and word timings is recorded as its own.
    let logs: String = fs::read_dir(w.project.join("logs"))
        .unwrap()
        .filter_map(|e| fs::read_to_string(e.unwrap().path()).ok())
        .collect();
    assert!(logs.contains("stand-in-voice"), "{logs}");
    assert!(logs.contains("stand-in-recogniser"), "{logs}");

    // Made by the sidecar, the voices are the sidecar's: nothing is left to make while it is the
    // choice, and going back to the provider's voice means the voices are made again, not reused
    // as if the provider had made them.
    let count = |estimate: &Value, kind: &str| {
        estimate["lines"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["kind"] == kind)
            .map_or(0, |l| l["count"].as_i64().unwrap())
    };
    let same = json(&run(&w, "estimate", &["--stand-in", "--json"]));
    assert_eq!(count(&same, "speech"), 0, "{same}");
    let other = json(&run(
        &w,
        "estimate",
        &["--stand-in", "--json", "--voice-provider", "default"],
    ));
    assert_eq!(count(&other, "speech"), 4, "{other}");
}

#[test]
fn the_choice_of_sidecar_is_remembered_and_default_goes_back() {
    let w = work();
    let first = run(
        &w,
        "estimate",
        &[&["--stand-in=priced", "--json"][..], &SIDECARS[..]].concat(),
    );
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    let again = run(&w, "estimate", &["--stand-in=priced", "--json"]);
    let said = String::from_utf8_lossy(&again.stderr).to_string();
    assert!(said.contains("voice provider: stand-in-voice"), "{said}");
    assert!(said.contains("recogniser: stand-in-recogniser"), "{said}");
    assert_eq!(cost(&json(&again), "speech"), 0);

    let back = run(
        &w,
        "estimate",
        &["--stand-in=priced", "--json", "--voice-provider", "default"],
    );
    let estimate = json(&back);
    assert!(cost(&estimate, "speech") > 0, "{estimate}");
    assert_eq!(
        cost(&estimate, "transcribe"),
        0,
        "the recogniser was not changed"
    );
    let after = run(&w, "estimate", &["--stand-in=priced", "--json"]);
    assert!(!String::from_utf8_lossy(&after.stderr).contains("voice provider"));
}

#[test]
fn a_sidecar_that_is_not_known_or_is_the_wrong_kind_stops_the_command_before_anything_is_made() {
    let w = work();
    let unknown = run(
        &w,
        "generate",
        &["--stand-in", "--voice-provider", "no-such-voice"],
    );
    assert_eq!(unknown.status.code(), Some(2));
    let said = String::from_utf8_lossy(&unknown.stderr).to_string();
    assert!(
        said.contains("no-such-voice") && said.contains("stand-in-voice"),
        "{said}"
    );
    let wrong = run(
        &w,
        "generate",
        &["--stand-in", "--voice-provider", "stand-in-recogniser"],
    );
    assert_eq!(wrong.status.code(), Some(2));
    let said = String::from_utf8_lossy(&wrong.stderr).to_string();
    assert!(
        said.contains("stand-in-recogniser") && said.contains("stand-in-voice"),
        "{said}"
    );
    // Nothing was made and nothing was remembered.
    assert_eq!(
        fs::read_dir(w.project.join("media")).map_or(0, |d| d.count()),
        0
    );
    let plain = run(&w, "estimate", &["--stand-in=priced", "--json"]);
    assert!(cost(&json(&plain), "speech") > 0);
}

#[test]
fn the_stand_in_sidecar_is_this_program_and_speaks_the_protocol() {
    let output = studio()
        .args(["sidecar", "stand-in", "transcribe"])
        .write_stdin(
            "{\"op\":\"hello\",\"protocol\":1}\n{\"op\":\"health\"}\n{\"op\":\"shutdown\"}\n",
        )
        .output()
        .unwrap();
    assert!(output.status.success());
    let lines: Vec<Value> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["kind"], "transcribe");
    assert_eq!(lines[0]["protocol"], 1);
    assert_eq!(lines[1]["ok"], true);
}

#[test]
fn doctor_starts_each_sidecar_and_says_whether_it_works() {
    let output = studio().args(["doctor", "--json"]).output().unwrap();
    let report = json(&output);
    let sidecars = report["sidecars"].as_array().unwrap();
    let names: Vec<&str> = sidecars
        .iter()
        .map(|s| s["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "stand-in-voice",
            "stand-in-recogniser",
            "whisper-small",
            "parler-indic"
        ]
    );
    for sidecar in &sidecars[..2] {
        assert_eq!(sidecar["ok"], true, "{sidecar}");
        assert!(
            sidecar["detail"].as_str().unwrap().contains("standin"),
            "{sidecar}"
        );
    }
}

/// The SHA-256 of a file that is in no registry.
const UNLISTED: &str = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";

#[test]
fn a_sidecar_with_a_model_that_is_not_registered_stops_before_anything_is_made_unless_allowed() {
    let w = work();
    let with_model = |command: &str, extra: &[&str]| {
        studio()
            .env("TOPSLATE_STANDIN_MODEL_SHA256", UNLISTED)
            .arg(command)
            .arg(&w.project)
            .args(["--stand-in=priced", "--voice-provider", "stand-in-voice"])
            .args(extra)
            .output()
            .unwrap()
    };
    // An estimate starts nothing and is still free and quick.
    assert!(with_model("estimate", &[]).status.success());

    // Making things: the sidecar is started first, found to have an unlisted model, and the
    // pictures (which cost money here) are never made.
    let stopped = with_model("generate", &["--approve", "1.00"]);
    assert_eq!(stopped.status.code(), Some(1));
    let said = String::from_utf8_lossy(&stopped.stderr).to_string();
    assert!(
        said.contains("model registry") && said.contains("--allow-unlisted-model"),
        "{said}"
    );
    assert!(said.contains("othing was spent"), "{said}");
    assert_eq!(
        fs::read_dir(w.project.join("media")).map_or(0, |d| d.count()),
        0
    );

    // The person may say to use it anyway; an agent's tools have no such argument.
    let allowed = with_model(
        "generate",
        &["--approve", "1.00", "--allow-unlisted-model", "--json"],
    );
    assert!(
        allowed.status.success(),
        "{}",
        String::from_utf8_lossy(&allowed.stderr)
    );
    assert!(fs::read_dir(w.project.join("media")).unwrap().count() > 0);
    // It is not remembered: the next run asks again.
    let w2 = work();
    let first = studio()
        .env("TOPSLATE_STANDIN_MODEL_SHA256", UNLISTED)
        .arg("generate")
        .arg(&w2.project)
        .args([
            "--stand-in",
            "--voice-provider",
            "stand-in-voice",
            "--allow-unlisted-model",
        ])
        .output()
        .unwrap();
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    let again = studio()
        .env("TOPSLATE_STANDIN_MODEL_SHA256", UNLISTED)
        .arg("run")
        .arg(&w2.project)
        .args(["--stand-in", "--preset", "draft-360"])
        .output()
        .unwrap();
    // Nothing is left to make, so the sidecar need not start and the render goes ahead.
    assert!(
        again.status.success(),
        "{}",
        String::from_utf8_lossy(&again.stderr)
    );
}

#[test]
fn the_registry_is_listed_and_a_file_is_checked_against_it() {
    let tmp = tempfile::tempdir().unwrap();
    let listed = studio()
        .args(["models", "list", "--json"])
        .output()
        .unwrap();
    assert!(listed.status.success());
    // The registry as shipped: one model, with its licence and where that was read.
    let models = json(&listed)["models"].clone();
    assert_eq!(models.as_array().unwrap().len(), 3, "{models}");
    assert_eq!(models[0]["name"], "whisper-ggml-small");
    assert_eq!(models[1]["name"], "indic-parler-tts");
    assert_eq!(models[2]["name"], "qwen3-8b-q4-k-m");
    assert_eq!(models[1]["gated"], true);
    assert_eq!(models[0]["licence"], "MIT");
    assert_eq!(models[0]["commercial_use"], true);
    let words = studio().args(["models", "list"]).output().unwrap();
    let said = String::from_utf8_lossy(&words.stdout).to_string();
    assert!(
        said.contains("whisper-ggml-small") && said.contains("licence MIT, read on 2026-11-15"),
        "{said}"
    );

    // A file nobody registered: it is named by its hash and size, and the command does not succeed.
    let file = tmp.path().join("mystery.bin");
    fs::write(&file, "test").unwrap();
    let unknown = studio()
        .args(["models", "check", file.to_str().unwrap(), "--json"])
        .output()
        .unwrap();
    assert_eq!(unknown.status.code(), Some(1));
    let message = json(&unknown)["error"]["message"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        message.contains(UNLISTED) && message.contains("4 bytes"),
        "{message}"
    );
    let said = studio()
        .args(["models", "check", file.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&said.stderr).contains("not in the model registry"));

    let missing = studio()
        .args([
            "models",
            "check",
            tmp.path().join("nothing").to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(missing.status.code(), Some(2));
}

#[test]
fn the_whisper_sidecar_says_what_to_install_when_its_program_or_its_model_is_missing() {
    let tmp = tempfile::tempdir().unwrap();
    let report = |cli: &Path, models: &Path| {
        let output = studio()
            .env("TOPSLATE_WHISPER_CLI", cli)
            .env("TOPSLATE_MODELS_DIR", models)
            .args(["doctor", "--json"])
            .output()
            .unwrap();
        json(&output)["sidecars"][2].clone()
    };
    let no_program = report(&tmp.path().join("no-whisper-cli"), tmp.path());
    assert_eq!(no_program["ok"], false);
    assert!(
        no_program["detail"]
            .as_str()
            .unwrap()
            .contains("brew install whisper-cpp"),
        "{no_program}"
    );
    let fake_cli = tmp.path().join("whisper-cli");
    fs::write(&fake_cli, "").unwrap();
    let no_model = report(&fake_cli, tmp.path());
    assert_eq!(no_model["ok"], false);
    assert!(
        no_model["detail"]
            .as_str()
            .unwrap()
            .contains("ggml-small.bin"),
        "{no_model}"
    );
}

/// Whisper on a real recording: the Phase A English sample (git-ignored, on the owner's Mac) and the
/// small model in `~/Library/Application Support/TopSlate/models`. Not run by `cargo test`, because
/// neither is in the repository; run it with `cargo test -p topslate-cli --test sidecar -- --ignored`.
#[test]
#[ignore = "needs whisper-cli, the small model and a sample recording that are not in the repository"]
fn the_whisper_sidecar_hears_a_real_english_recording() {
    let sample = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../samples/real-run/language-test/en1k.mp4")
        .canonicalize()
        .expect("the English sample");
    let requests = format!(
        "{}\n{}\n",
        serde_json::json!({"op": "hello", "protocol": 1}),
        serde_json::json!({"op": "transcribe", "audio": sample, "audio_ms": 16_400, "language": "en"})
    );
    let output = studio()
        .args(["sidecar", "whisper", "--model", "ggml-small.bin"])
        .write_stdin(requests)
        .output()
        .unwrap();
    let lines: Vec<Value> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines[0]["ok"], true, "{}", lines[0]);
    assert_eq!(
        lines[0]["model"]["sha256"],
        "1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b"
    );
    assert_eq!(lines[1]["ok"], true, "{}", lines[1]);
    let words: Vec<&str> = lines[1]["words"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["text"].as_str().unwrap())
        .collect();
    assert_eq!(words.len(), 37, "{words:?}");
    assert_eq!(&words[..4], ["Every", "lithium", "ion", "battery"]);
}
