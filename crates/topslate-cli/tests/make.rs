//! `topslate make`, as a person or the desktop app runs it, with stand-ins so nothing is spent.

use std::path::{Path, PathBuf};
use std::time::Duration;

use assert_cmd::Command;
use serde_json::Value;

fn studio() -> Command {
    let mut command = assert_cmd::cargo::cargo_bin_cmd!("topslate");
    command
        .env(
            "TOPSLATE_FFMPEG_DIR",
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/ffmpeg/out/bin"),
        )
        .env("TOPSLATE_KEYCHAIN", "off")
        .timeout(Duration::from_secs(120));
    command
}

fn project(tmp: &Path) -> PathBuf {
    let dir = tmp.join("chai.topslate");
    let out = studio()
        .args(["new"])
        .arg(&dir)
        .args(["--title", "Chai", "--thesis", "Chai is made at dawn."])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    dir
}

fn json(output: &std::process::Output) -> Value {
    let text = String::from_utf8_lossy(&output.stdout);
    serde_json::from_str(text.trim().lines().last().unwrap_or("null")).unwrap()
}

fn jobs(dir: &Path) -> usize {
    topslate_store::ProjectStore::open(dir)
        .unwrap()
        .jobs()
        .unwrap()
        .len()
}

#[test]
fn a_picture_is_made_with_the_free_stand_ins_and_kept_in_the_project() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = project(tmp.path());
    let out = studio()
        .args(["--json", "make"])
        .arg(&dir)
        .args(["picture", "--prompt", "A clay cup of chai", "--stand-in"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let made = &json(&out)["made"];
    assert_eq!(made["kind"], "picture");
    assert_eq!(made["spent"], 0);
    assert!(Path::new(made["file"].as_str().unwrap()).is_file());
    assert_eq!(jobs(&dir), 1);
}

#[test]
fn the_price_only_says_the_price_and_makes_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = project(tmp.path());
    let out = studio()
        .args(["--json", "make"])
        .arg(&dir)
        .args([
            "voice",
            "--prompt",
            "Chai is made at dawn.",
            "--stand-in=priced",
            "--price-only",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let answer = json(&out);
    assert!(
        answer["estimate"]["total"].as_i64().unwrap() > 0,
        "{answer}"
    );
    assert!(answer["made"].is_null());
    assert_eq!(jobs(&dir), 0);
}

#[test]
fn a_priced_make_without_approval_stops_with_its_price_and_makes_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = project(tmp.path());
    let out = studio()
        .args(["--json", "make"])
        .arg(&dir)
        .args([
            "music",
            "--prompt",
            "Warm morning tabla",
            "--stand-in=priced",
        ])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(3),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(json(&out)["error"]["code"], "needs_approval");
    assert_eq!(jobs(&dir), 0);
}

#[test]
fn a_shape_that_does_not_exist_is_refused_in_words() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = project(tmp.path());
    let out = studio()
        .args(["make"])
        .arg(&dir)
        .args([
            "picture",
            "--prompt",
            "A cup",
            "--shape",
            "4:3",
            "--stand-in",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("16:9 or 9:16"));
}

fn picture(dir: &Path, name: &str, w: u32, h: u32) -> PathBuf {
    let file = dir.join(name);
    topslate_media::Ffmpeg::at(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/ffmpeg/out/bin"),
        topslate_media::Limits::default(),
    )
    .unwrap()
    .test_picture(&file, w, h)
    .unwrap();
    file
}

#[test]
fn a_video_is_made_from_a_first_and_a_last_frame_with_the_placeholders() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = project(tmp.path());
    let first = picture(tmp.path(), "a.png", 320, 180);
    let last = picture(tmp.path(), "b.png", 256, 144);
    let out = studio()
        .args(["--json", "make"])
        .arg(&dir)
        .args(["video", "--prompt", "Steam rising", "--first-frame"])
        .arg(&first)
        .arg("--last-frame")
        .arg(&last)
        .args(["--seconds", "5", "--stand-in"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let made = &json(&out)["made"];
    assert_eq!(made["kind"], "video");
    assert!(Path::new(made["file"].as_str().unwrap()).is_file());
}

#[test]
fn an_upscale_needs_no_words_and_resume_with_nothing_waiting_says_so() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = project(tmp.path());
    let pic = picture(tmp.path(), "p.png", 320, 180);
    let out = studio()
        .args(["--json", "make"])
        .arg(&dir)
        .args(["upscale", "--picture"])
        .arg(&pic)
        .arg("--stand-in")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(json(&out)["made"]["kind"], "upscale");
    let out = studio()
        .args(["--json", "resume"])
        .arg(&dir)
        .arg("--stand-in")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(json(&out)["finished"].as_array().map(Vec::len), Some(0));
}

#[test]
fn a_kind_without_the_file_it_needs_is_refused_in_words() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = project(tmp.path());
    let out = studio()
        .args(["make"])
        .arg(&dir)
        .args(["lipsync", "--stand-in"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("--video"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}
