//! `topslate render --copy` (D9), end to end.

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

/// The four prototype scenes, all clips of one 20 s 640×360 video with a key frame every 2 s.
fn project(size: &str) -> (tempfile::TempDir, PathBuf) {
    project_of(
        size,
        20,
        [(3.5, 5.5), (10.5, 3.5), (14.25, 3.0), (0.0, 2.0)],
    )
}

fn project_of(size: &str, seconds: u32, clips: [(f64, f64); 4]) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let spec = tmp.path().join("v.video.spec.md");
    fs::write(&spec, SPEC).unwrap();
    let project = tmp.path().join("p.topslate");
    studio()
        .args(["new", project.to_str().unwrap(), "--spec"])
        .arg(&spec)
        .assert()
        .success();
    let video = tmp.path().join("talk.mp4");
    let made = std::process::Command::new(helper().join("ffmpeg"))
        .args(["-v", "error", "-y", "-f", "lavfi", "-i"])
        .arg(format!("testsrc2=size={size}:rate=24:duration={seconds}"))
        .args(["-f", "lavfi", "-i"])
        .arg(format!("sine=frequency=440:duration={seconds}"))
        .args(["-c:v", "h264_videotoolbox", "-b:v", "2000k", "-g", "48"])
        .args(["-force_key_frames", "expr:gte(t,n_forced*2)"])
        .args(["-pix_fmt", "yuv420p", "-c:a", "aac_at"])
        .arg(&video)
        .status()
        .unwrap();
    assert!(made.success());
    studio()
        .args(["import", project.to_str().unwrap()])
        .arg(&video)
        .assert()
        .success();
    let mut doc = topslate_spec::VideoSpec::parse(
        &fs::read_to_string(project.join("video.spec.md")).unwrap(),
    )
    .unwrap();
    doc.front.schema_version = "1.1.0".to_string();
    // From 3.5 s for 5.5 s, then three more between key frames.
    for (scene, (from, length)) in doc.front.scenes.iter_mut().zip(clips) {
        scene.duration_sec = length;
        scene.footage = Some(topslate_spec::FootageSpec {
            file: "talk.mp4".to_string(),
            in_sec: from,
            out_sec: from + length,
            reframe: Vec::new(),
        });
    }
    fs::write(project.join("video.spec.md"), doc.to_markdown()).unwrap();
    (tmp, project)
}

fn render(project: &Path, extra: &[&str]) -> Value {
    let out = studio()
        .args(["--json", "render", project.to_str().unwrap()])
        .args(["--preset", "draft-360"])
        .args(extra)
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice::<Value>(&out.stdout).unwrap()["renders"][0].clone()
}

#[test]
fn footage_of_the_exports_own_size_is_copied_and_the_file_passes_its_checks() {
    let (_tmp, p) = project("640x360");
    let report = render(&p, &["--copy"]);
    assert_eq!(report["passed"], true, "{report}");
    assert_eq!(report["copy"]["copied"], true, "{report}");
    let reencoded = report["copy"]["reencoded_frames"].as_u64().unwrap();
    let copied = report["copy"]["copied_frames"].as_u64().unwrap();
    // 3.5, 10.5 and 14.25 s each start before a key frame; 0.0 is one.
    assert_eq!(reencoded + copied, report["frames"].as_u64().unwrap());
    assert!(reencoded > 0 && copied > reencoded * 2, "{report}");
}

#[test]
fn a_video_of_another_size_says_why_it_was_drawn_again() {
    let (_tmp, p) = project("320x180");
    let report = render(&p, &["--copy"]);
    assert_eq!(report["passed"], true, "{report}");
    assert_eq!(report["copy"]["copied"], false);
    let why = report["copy"]["reasons"][0].as_str().unwrap();
    assert!(why.contains("320×180"), "{why}");
    let text = studio()
        .args([
            "render",
            p.to_str().unwrap(),
            "--preset",
            "draft-360",
            "--copy",
        ])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&text.stdout);
    assert!(
        text.contains("drawn again, not copied") && text.contains("320×180"),
        "{text}"
    );
}

#[test]
fn without_the_flag_nothing_is_copied_and_nothing_is_said() {
    let (_tmp, p) = project("640x360");
    assert!(render(&p, &[])["copy"].is_null());
}

/// `cargo test -p topslate-cli --test copy --release -- --ignored --nocapture`: the time for 60 s of
/// footage, copied and drawn again. Not a pass-or-fail test.
#[test]
#[ignore = "a measurement, not a check"]
fn measure_sixty_seconds_copied_against_drawn() {
    let (_tmp, p) = project_of(
        "640x360",
        80,
        [(3.5, 15.0), (21.5, 15.0), (41.25, 15.0), (61.0, 15.0)],
    );
    for (name, extra) in [("drawn", vec![]), ("copied", vec!["--copy"])] {
        let started = std::time::Instant::now();
        let report = render(&p, &extra);
        eprintln!(
            "{name}: {:.2} s for {} frames; passed {}; {}",
            started.elapsed().as_secs_f64(),
            report["frames"],
            report["passed"],
            report["copy"]
        );
    }
}
