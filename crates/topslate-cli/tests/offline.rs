//! `--offline`: a run that would call a cloud service is refused before it starts, and a run that
//! is all local works with the network switched off. The network is switched off by macOS's own
//! sandbox (`sandbox-exec`, denying every network operation), so "opens no connection" is checked
//! by the system, not by the program's word; a control shows the sandbox does stop a run that needs
//! the network.

use std::fs;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::Duration;

use assert_cmd::Command;
use serde_json::Value;

const SPEC: &str = include_str!("../../topslate-spec/tests/fixtures/prototype.video.spec.md");
const NO_NETWORK: &str = "(version 1)(allow default)(deny network*)";

fn helper() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/ffmpeg/out/bin")
}

/// `topslate`, run inside a sandbox that denies the network.
fn studio_without_network() -> Command {
    let mut command = Command::new("/usr/bin/sandbox-exec");
    command
        .args(["-p", NO_NETWORK])
        .arg(assert_cmd::cargo::cargo_bin!("topslate"))
        .env("TOPSLATE_FFMPEG_DIR", helper())
        .env("TOPSLATE_KEYCHAIN", "off")
        .timeout(Duration::from_secs(300));
    command
}

struct Work {
    _tmp: tempfile::TempDir,
    spec: PathBuf,
    project: PathBuf,
    pictures: PathBuf,
}

/// The sample script, and a folder with one picture for each of its four scenes.
fn work() -> Work {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().canonicalize().unwrap();
    let spec = dir.join("batteries.video.spec.md");
    fs::write(&spec, SPEC).unwrap();
    let pictures = dir.join("pictures");
    fs::create_dir_all(&pictures).unwrap();
    let ffmpeg = topslate_media::Ffmpeg::at(&helper(), topslate_media::Limits::default()).unwrap();
    for i in 1..=4 {
        ffmpeg
            .test_picture(&pictures.join(format!("{i}.png")), 640, 360)
            .unwrap();
    }
    Work {
        _tmp: tmp,
        project: dir.join("batteries.topslate"),
        spec,
        pictures,
    }
}

fn said(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).to_string()
}

#[test]
fn an_offline_run_that_would_call_the_cloud_is_refused_before_anything_is_made_and_says_why() {
    let w = work();
    let output = studio_without_network()
        .arg("run")
        .arg(&w.spec)
        .args(["--offline", "--preset", "draft-360"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2), "{}", said(&output));
    let text = said(&output);
    // Each step that would use the cloud is named, with the local way to do it.
    for (step, fix) in [
        ("pictures", "--pictures"),
        ("voices", "--voices"),
        ("word timings", "--recogniser"),
        ("music", "--no-music"),
    ] {
        assert!(
            text.contains(step) && text.contains(fix),
            "{step}/{fix}: {text}"
        );
    }
    assert_eq!(
        fs::read_dir(w.project.join("media")).map_or(0, |d| d.count()),
        0,
        "nothing was made"
    );
}

#[test]
fn an_all_local_offline_run_makes_a_video_with_the_network_switched_off_and_spends_nothing() {
    let w = work();
    let output = studio_without_network()
        .arg("run")
        .arg(&w.spec)
        .args(["--offline", "--pictures"])
        .arg(&w.pictures)
        .args([
            "--voice-provider",
            "stand-in-voice",
            "--recogniser",
            "stand-in-recogniser",
        ])
        .args(["--no-music", "--preset", "draft-360", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", said(&output));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["generate"]["spent"], 0, "{report}");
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
    // Stand-ins are local too: --offline with --stand-in is allowed.
    let w2 = work();
    let stand_in = studio_without_network()
        .arg("run")
        .arg(&w2.spec)
        .args(["--offline", "--stand-in", "--preset", "draft-360"])
        .output()
        .unwrap();
    assert!(stand_in.status.success(), "{}", said(&stand_in));
}

#[test]
fn offline_research_needs_a_text_server_on_this_computer() {
    let w = work();
    let made = studio_without_network()
        .args(["new"])
        .arg(&w.project)
        .args(["--title", "Rain", "--thesis", "Roofs can catch it."])
        .output()
        .unwrap();
    assert!(made.status.success(), "{}", said(&made));
    let no_text = studio_without_network()
        .arg("research")
        .arg(&w.project)
        .arg("--offline")
        .output()
        .unwrap();
    assert_eq!(no_text.status.code(), Some(2));
    assert!(
        said(&no_text).contains("--text-provider local"),
        "{}",
        said(&no_text)
    );
    let elsewhere = studio_without_network()
        .env("TOPSLATE_TEXT_PROVIDER_URL", "https://api.example.com/v1/")
        .arg("research")
        .arg(&w.project)
        .args(["--offline", "--text-provider", "local"])
        .output()
        .unwrap();
    assert_eq!(elsewhere.status.code(), Some(2));
    assert!(
        said(&elsewhere).contains("not on this computer"),
        "{}",
        said(&elsewhere)
    );
}

#[test]
fn the_sandbox_does_stop_a_run_that_needs_the_network() {
    // A text server on this computer that the program would reach: under the sandbox it cannot,
    // so the research fails and the server sees nobody. This is what makes the passing offline run
    // above mean "no connection was opened".
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let url = format!(
        "http://127.0.0.1:{}/v1/",
        listener.local_addr().unwrap().port()
    );
    let w = work();
    let made = studio_without_network()
        .args(["new"])
        .arg(&w.project)
        .args(["--title", "Rain", "--thesis", "Roofs can catch it."])
        .output()
        .unwrap();
    assert!(made.status.success());
    let blocked = studio_without_network()
        .env("TOPSLATE_TEXT_PROVIDER_URL", &url)
        .arg("research")
        .arg(&w.project)
        .args(["--stand-in", "--text-provider", "local"])
        .output()
        .unwrap();
    assert!(
        !blocked.status.success(),
        "it reached the network: {}",
        said(&blocked)
    );
    assert!(listener.accept().is_err(), "the server was reached");
}
