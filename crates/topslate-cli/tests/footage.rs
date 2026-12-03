//! `topslate import` and `topslate assets` (D1), end to end.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use assert_cmd::Command;
use serde_json::Value;

const SPEC: &str = include_str!("../../topslate-spec/tests/fixtures/prototype.video.spec.md");

fn helper() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/ffmpeg/out/bin")
}

fn studio() -> Command {
    let mut command = assert_cmd::cargo::cargo_bin_cmd!("topslate");
    command
        .env("TOPSLATE_FFMPEG_DIR", helper())
        .env("TOPSLATE_KEYCHAIN", "off")
        .timeout(Duration::from_secs(300));
    command
}

#[test]
fn a_video_is_imported_listed_and_a_non_video_is_refused_with_what_is_accepted() {
    let tmp = tempfile::tempdir().unwrap();
    let spec = tmp.path().join("v.video.spec.md");
    fs::write(&spec, SPEC).unwrap();
    let project = tmp.path().join("p.topslate");
    studio()
        .args([
            "new",
            project.to_str().unwrap(),
            "--spec",
            spec.to_str().unwrap(),
        ])
        .assert()
        .success();

    let video = tmp.path().join("my talk.mp4");
    let made = std::process::Command::new(helper().join("ffmpeg"))
        .args(["-v", "error", "-y", "-f", "lavfi", "-i"])
        .arg("testsrc2=size=320x180:rate=25:duration=1")
        .args([
            "-vf",
            "format=yuv420p",
            "-c:v",
            "h264_videotoolbox",
            "-f",
            "mp4",
        ])
        .arg(&video)
        .status()
        .unwrap();
    assert!(made.success());
    let notes = tmp.path().join("notes.mp4");
    fs::write(&notes, "not a video").unwrap();

    let out = studio()
        .args(["--json", "import", project.to_str().unwrap()])
        .arg(&video)
        .arg(&notes)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2), "one of two was refused");
    let answer: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(answer["imported"].as_array().unwrap().len(), 1);
    assert_eq!(answer["imported"][0]["probe"]["display_width"], 320);
    let reason = answer["refused"][0]["reason"].as_str().unwrap();
    assert!(
        reason.contains("notes.mp4") && reason.contains("MP4 or MOV"),
        "{reason}"
    );

    let out = studio()
        .args(["--json", "assets", project.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out.status.success());
    let listed: Value = serde_json::from_slice(&out.stdout).unwrap();
    let videos = listed["videos"].as_array().unwrap();
    assert_eq!(videos.len(), 1);
    assert_eq!(videos[0]["name"], "my talk.mp4");
    assert_eq!(
        videos[0]["probe"]["video"]["frame_rate"],
        serde_json::json!([25, 1])
    );

    let text = studio()
        .args(["assets", project.to_str().unwrap()])
        .output()
        .unwrap();
    let text = String::from_utf8(text.stdout).unwrap();
    assert!(
        text.contains("my talk.mp4") && text.contains("320×180"),
        "{text}"
    );
}
