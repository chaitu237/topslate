//! `topslate run --pictures FOLDER --voices FOLDER` on a project where one scene plays a clip of
//! the creator's own video: that scene brings its own picture and sound, so the folders need
//! nothing for it, and the other scenes keep their places (`3.png` is still the third scene).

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

/// Makes `out` with the helper FFmpeg from one or two of its test sources.
fn make(out: &Path, sources: &[&str], extra: &[&str]) {
    let mut command = std::process::Command::new(helper().join("ffmpeg"));
    command.args(["-v", "error", "-y"]);
    for source in sources {
        command.args(["-f", "lavfi", "-i", source]);
    }
    let made = command.args(extra).arg(out).status().unwrap();
    assert!(made.success(), "{} was not made", out.display());
}

#[test]
fn a_footage_scene_needs_nothing_in_the_pictures_or_voices_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let spec_file = tmp.path().join("v.video.spec.md");
    fs::write(&spec_file, SPEC).unwrap();
    let project = tmp.path().join("p.topslate");
    studio()
        .args(["new", project.to_str().unwrap(), "--spec"])
        .arg(&spec_file)
        .assert()
        .success();
    let clip = tmp.path().join("pour.mp4");
    make(
        &clip,
        &[
            "testsrc2=size=160x90:rate=24:duration=6",
            "sine=frequency=300:sample_rate=48000:duration=6",
        ],
        &[
            "-vf",
            "format=yuv420p",
            "-c:v",
            "h264_videotoolbox",
            "-c:a",
            "aac_at",
            "-f",
            "mp4",
        ],
    );
    studio()
        .args(["import", project.to_str().unwrap()])
        .arg(&clip)
        .assert()
        .success();
    // The second scene plays the clip and keeps its line, shown as text over it.
    let mut spec = topslate_spec::VideoSpec::parse(SPEC).unwrap();
    spec.front.schema_version = "1.1.0".to_string();
    spec.front.scenes[1].duration_sec = 5.0;
    spec.front.scenes[1].footage = Some(topslate_spec::FootageSpec {
        file: "pour.mp4".to_string(),
        in_sec: 0.0,
        out_sec: 5.0,
        reframe: Vec::new(),
    });
    assert!(!spec.front.scenes[1].narration.is_empty());
    fs::write(project.join("video.spec.md"), spec.to_markdown()).unwrap();

    // Pictures and recordings for scenes 1, 3 and 4 only, named by their places.
    let (pictures, voices) = (tmp.path().join("pictures"), tmp.path().join("voices"));
    fs::create_dir_all(&pictures).unwrap();
    fs::create_dir_all(&voices).unwrap();
    for n in [1, 3, 4] {
        let picture = format!("testsrc2=size=640x360:rate=1:duration={n}");
        make(
            &pictures.join(format!("{n}.png")),
            &[&picture],
            &["-frames:v", "1"],
        );
        let tone = format!(
            "sine=frequency={}:sample_rate=24000:duration=3",
            200 + n * 100
        );
        make(&voices.join(format!("{n}.wav")), &[&tone], &[]);
    }

    let out = studio()
        .args([
            "--json",
            "run",
            project.to_str().unwrap(),
            "--stand-in",
            "--pictures",
        ])
        .arg(&pictures)
        .arg("--voices")
        .arg(&voices)
        .args(["--no-music", "--preset", "draft-360"])
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{said}");
    let answer: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(answer["renders"][0]["passed"], true, "{answer}");
    assert_eq!(answer["generate"]["spent"], 0, "{answer}");
    assert_eq!(
        answer["generate"]["failed"],
        serde_json::json!([]),
        "{answer}"
    );
}
