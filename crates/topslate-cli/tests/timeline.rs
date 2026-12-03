//! `topslate export-timeline` (D6), end to end.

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

/// The prototype's four scenes with a 20 s video imported; the first `clips` scenes become
/// 6 s clips of it (from 2 s, 4 s, ...), the rest stay made.
fn project(clips: usize) -> (tempfile::TempDir, PathBuf) {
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
        .arg("testsrc2=size=320x180:rate=24:duration=20")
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
    for (i, scene) in doc.front.scenes.iter_mut().take(clips).enumerate() {
        scene.duration_sec = 6.0;
        scene.footage = Some(topslate_spec::FootageSpec {
            file: "talk.mp4".to_string(),
            in_sec: 2.0 * (i as f64 + 1.0),
            out_sec: 2.0 * (i as f64 + 1.0) + 6.0,
            reframe: Vec::new(),
        });
    }
    fs::write(project.join("video.spec.md"), doc.to_markdown()).unwrap();
    (tmp, project)
}

fn export(project: &Path, args: &[&str]) -> (i32, Value) {
    let out = studio()
        .args(["--json", "export-timeline", project.to_str().unwrap()])
        .args(args)
        .output()
        .unwrap();
    let answer = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("not JSON ({e}): {}", String::from_utf8_lossy(&out.stdout)));
    (out.status.code().unwrap(), answer)
}

#[test]
fn footage_only_writes_both_files() {
    let (tmp, p) = project(4);
    let otio = tmp.path().join("cut.otio");
    let edl = tmp.path().join("cut.edl");
    let (code, answer) = export(
        &p,
        &[
            "--otio",
            otio.to_str().unwrap(),
            "--edl",
            edl.to_str().unwrap(),
        ],
    );
    assert_eq!(code, 0, "{answer}");
    let json: Value = serde_json::from_str(&fs::read_to_string(&otio).unwrap()).unwrap();
    let clips = json["tracks"]["children"][0]["children"]
        .as_array()
        .unwrap();
    assert_eq!(clips.len(), 4);
    assert_eq!(clips[1]["source_range"]["start_time"]["value"], 96.0);
    assert_eq!(clips[1]["source_range"]["duration"]["value"], 144.0);
    let text = fs::read_to_string(&edl).unwrap();
    assert!(
        text.contains("00:00:04:00 00:00:10:00 01:00:06:00 01:00:12:00"),
        "{text}"
    );
    // A second run does not replace what is there.
    let (code, _) = export(&p, &["--otio", otio.to_str().unwrap()]);
    assert_eq!(code, 2);
}

#[test]
fn a_made_scene_refuses_the_edl_and_writes_nothing() {
    let (tmp, p) = project(3);
    let edl = tmp.path().join("cut.edl");
    let (code, answer) = export(&p, &["--edl", edl.to_str().unwrap()]);
    assert_eq!(code, 2, "{answer}");
    let reason = answer["error"]["message"].as_str().unwrap();
    assert!(
        reason.contains("EDL") && reason.contains("scene_04"),
        "{reason}"
    );
    assert!(!edl.exists());
}

#[test]
fn a_piece_already_beside_the_file_is_used_as_it_is() {
    let (tmp, p) = project(3);
    let otio = tmp.path().join("cut.otio");
    let piece = tmp.path().join("cut.scene-04.mp4");
    fs::write(&piece, b"x").unwrap();
    let (code, answer) = export(&p, &["--otio", otio.to_str().unwrap()]);
    assert_eq!(code, 0, "{answer}");
    assert_eq!(
        fs::read(&piece).unwrap(),
        b"x",
        "a piece that is there is never replaced"
    );
    let json: Value = serde_json::from_str(&fs::read_to_string(&otio).unwrap()).unwrap();
    let clips = json["tracks"]["children"][0]["children"]
        .as_array()
        .unwrap();
    assert_eq!(
        clips[3]["media_reference"]["target_url"],
        "cut.scene-04.mp4"
    );
}

#[test]
fn a_made_scene_that_is_not_made_yet_says_so_and_writes_nothing() {
    let (tmp, p) = project(3);
    let otio = tmp.path().join("cut.otio");
    let (code, answer) = export(
        &p,
        &[
            "--otio",
            otio.to_str().unwrap(),
            "--piece-preset",
            "draft-360",
        ],
    );
    assert_eq!(code, 4, "{answer}");
    assert!(!otio.exists());
    assert!(!tmp.path().join("cut.scene-04.mp4").exists());
}

#[test]
fn a_made_scene_is_rendered_beside_the_file_and_pointed_at() {
    let (tmp, p) = project(3);
    studio()
        .args(["generate", p.to_str().unwrap(), "--stand-in"])
        .assert()
        .success();
    let otio = tmp.path().join("cut.otio");
    let (code, answer) = export(
        &p,
        &[
            "--otio",
            otio.to_str().unwrap(),
            "--piece-preset",
            "draft-360",
        ],
    );
    assert_eq!(code, 0, "{answer}");
    let piece = tmp.path().join("cut.scene-04.mp4");
    let probe = std::process::Command::new(helper().join("ffprobe"))
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "csv=p=0",
        ])
        .arg(&piece)
        .output()
        .unwrap();
    let seconds: f64 = String::from_utf8_lossy(&probe.stdout)
        .trim()
        .parse()
        .unwrap();
    let names: Vec<_> = fs::read_dir(tmp.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        !names
            .iter()
            .any(|n| n.contains("partial") || n.ends_with(".srt")),
        "{names:?}"
    );
    let json: Value = serde_json::from_str(&fs::read_to_string(&otio).unwrap()).unwrap();
    let clips = json["tracks"]["children"][0]["children"]
        .as_array()
        .unwrap();
    assert_eq!(
        clips[3]["media_reference"]["target_url"],
        "cut.scene-04.mp4"
    );
    // The scene's own length (the voice may have set it), as frames at 24 a second.
    let frames = clips[3]["source_range"]["duration"]["value"]
        .as_f64()
        .unwrap();
    assert!(
        (seconds - frames / 24.0).abs() < 0.1,
        "{seconds} s against {frames} frames"
    );
}

#[test]
fn the_media_path_is_written_whole_even_when_the_project_is_given_as_a_relative_path() {
    let (tmp, p) = project(4);
    let name = p.file_name().unwrap().to_string_lossy().into_owned();
    let out = studio()
        .current_dir(tmp.path())
        .args(["--json", "export-timeline", &name, "--otio", "cut.otio"])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let json: Value =
        serde_json::from_str(&fs::read_to_string(tmp.path().join("cut.otio")).unwrap()).unwrap();
    let url = json["tracks"]["children"][0]["children"][0]["media_reference"]["target_url"]
        .as_str()
        .unwrap();
    assert!(Path::new(url).is_absolute(), "{url}");
    assert!(Path::new(url).is_file(), "{url}");
}
