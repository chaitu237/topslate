//! `topslate highlights` and `topslate clips` (D7). The stand-in picks evenly spaced moments
//! and spends nothing. The five projects are 9:16 clips of the heard words.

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
        .timeout(Duration::from_secs(180));
    command
}

struct Work {
    _tmp: tempfile::TempDir,
    project: PathBuf,
}

impl Work {
    fn run(&self, args: &[&str]) -> (i32, Value, String) {
        let mut all = vec!["--json", args[0], self.project.to_str().unwrap()];
        all.extend(&args[1..]);
        let out = studio().args(&all).output().unwrap();
        let said = String::from_utf8_lossy(&out.stderr).into_owned();
        let answer = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
            panic!(
                "{args:?} did not answer with JSON ({e}): {} {said}",
                String::from_utf8_lossy(&out.stdout)
            )
        });
        (out.status.code().unwrap_or(1), answer, said)
    }

    fn ok(&self, args: &[&str]) -> Value {
        let (code, answer, said) = self.run(args);
        assert_eq!(code, 0, "{args:?}: {answer} {said}");
        answer
    }
}

fn work() -> Work {
    let tmp = tempfile::tempdir().unwrap();
    let spec_file = tmp.path().join("v.video.spec.md");
    fs::write(&spec_file, SPEC).unwrap();
    let project = tmp.path().join("p.topslate");
    studio()
        .args([
            "new",
            project.to_str().unwrap(),
            "--spec",
            spec_file.to_str().unwrap(),
        ])
        .assert()
        .success();
    let video = tmp.path().join("talk.mp4");
    let made = std::process::Command::new(helper().join("ffmpeg"))
        .args(["-v", "error", "-y", "-f", "lavfi", "-i"])
        .arg("testsrc2=size=160x90:rate=24:duration=30")
        .args([
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=300:sample_rate=48000:duration=30",
        ])
        .args([
            "-vf",
            "format=yuv420p",
            "-c:v",
            "h264_videotoolbox",
            "-c:a",
            "aac_at",
            "-f",
            "mp4",
        ])
        .arg(&video)
        .status()
        .unwrap();
    assert!(made.success());
    studio()
        .args(["import", project.to_str().unwrap()])
        .arg(&video)
        .assert()
        .success();
    let mut spec = topslate_spec::VideoSpec::parse(SPEC).unwrap();
    spec.front.schema_version = "1.1.0".to_string();
    spec.front.scenes.truncate(1);
    spec.front.scenes[0].narration = String::new();
    spec.front.scenes[0].duration_sec = 20.0;
    spec.front.scenes[0].footage = Some(topslate_spec::FootageSpec {
        file: "talk.mp4".to_string(),
        in_sec: 2.0,
        out_sec: 22.0,
        reframe: Vec::new(),
    });
    fs::write(project.join("video.spec.md"), spec.to_markdown()).unwrap();
    Work { _tmp: tmp, project }
}

#[test]
fn the_stand_in_spends_nothing_and_makes_five_projects_that_pass_their_checks() {
    let w = work();
    w.ok(&[
        "transcribe",
        "--stand-in",
        "--recogniser",
        "stand-in-recogniser",
    ]);
    let chosen = w.ok(&[
        "highlights",
        "--stand-in",
        "--count",
        "5",
        "--seconds",
        "1.2-2",
    ]);
    assert_eq!(chosen["spent"], 0);
    assert_eq!(chosen["highlights"].as_array().unwrap().len(), 5);

    let made = w.ok(&["clips"]);
    let projects = made["projects"].as_array().unwrap();
    assert_eq!(projects.len(), 5);
    for project in projects {
        let path = PathBuf::from(project.as_str().unwrap());
        let spec = fs::read_to_string(path.join("video.spec.md")).unwrap();
        assert!(spec.contains("9:16"), "{spec}");
        assert!(spec.contains("footage:"), "{spec}");
        let listed = studio()
            .args(["--json", "transcript", path.to_str().unwrap()])
            .output()
            .unwrap();
        assert!(
            listed.status.success(),
            "{}",
            String::from_utf8_lossy(&listed.stderr)
        );
        let words: Value = serde_json::from_slice(&listed.stdout).unwrap();
        assert!(!words["words"].as_array().unwrap().is_empty(), "{words}");
        let rendered = studio()
            .args([
                "--json",
                "render",
                path.to_str().unwrap(),
                "--preset",
                "draft-360-vertical",
            ])
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&rendered.stderr);
        assert!(
            rendered.status.success(),
            "{} {said}",
            String::from_utf8_lossy(&rendered.stdout)
        );
        let report: Value = serde_json::from_slice(&rendered.stdout).unwrap();
        assert_eq!(report["renders"][0]["passed"], true, "{report}");
    }
}
