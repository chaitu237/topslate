//! `topslate edit`, `topslate undo` and `topslate redo` (D4), end to end.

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

struct Work {
    _tmp: tempfile::TempDir,
    project: PathBuf,
}

impl Work {
    /// Runs `topslate --json <args>` on the project; the exit code and the one JSON answer.
    fn run(&self, args: &[&str]) -> (i32, Value) {
        let mut all = vec!["--json", args[0], self.project.to_str().unwrap()];
        all.extend(&args[1..]);
        let out = studio().args(&all).output().unwrap();
        let answer = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
            panic!(
                "{args:?} did not answer with JSON ({e}): {} {}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            )
        });
        (out.status.code().unwrap(), answer)
    }

    fn ok(&self, args: &[&str]) -> Value {
        let (code, answer) = self.run(args);
        assert_eq!(code, 0, "{args:?}: {answer}");
        answer
    }

    fn refused(&self, args: &[&str]) -> String {
        let (code, answer) = self.run(args);
        assert_eq!(code, 2, "{args:?}: {answer}");
        answer["error"]["message"].as_str().unwrap().to_string()
    }

    fn spec(&self) -> String {
        fs::read_to_string(self.project.join("video.spec.md")).unwrap()
    }
}

/// A project from the prototype (four made scenes), with a 20-second video imported as `talk.mp4`
/// and the second scene made a clip of it from 5 s to 13 s.
fn work() -> Work {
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
    let mut spec = topslate_spec::VideoSpec::parse(
        &fs::read_to_string(project.join("video.spec.md")).unwrap(),
    )
    .unwrap();
    spec.front.schema_version = "1.1.0".to_string();
    spec.front.scenes[1].duration_sec = 8.0;
    spec.front.scenes[1].footage = Some(topslate_spec::FootageSpec {
        file: "talk.mp4".to_string(),
        in_sec: 5.0,
        out_sec: 13.0,
        reframe: Vec::new(),
    });
    fs::write(project.join("video.spec.md"), spec.to_markdown()).unwrap();
    Work { _tmp: tmp, project }
}

fn scene<'a>(answer: &'a Value, id: &str) -> &'a Value {
    answer["scenes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == id)
        .unwrap_or_else(|| panic!("no scene {id} in {answer}"))
}

#[test]
fn undo_with_nothing_to_undo_says_so_and_so_does_redo() {
    let w = work();
    // The change made by hand to the spec file is itself an edit: it is taken in, and taken back.
    let back = w.ok(&["undo"]);
    assert!(scene(&back, "scene_02")["footage"].is_null());
    assert!(!w.spec().contains("footage"));
    // Now there is nothing left.
    assert!(w.refused(&["undo"]).contains("nothing to undo"));
    w.ok(&["redo"]);
    assert!(w.spec().contains("footage"));
    assert!(w.refused(&["redo"]).contains("nothing to redo"));
}

#[test]
fn slip_trim_and_roll_move_a_clips_points_and_undo_and_redo_walk_the_history() {
    let w = work();
    let before = w.spec();

    // The hand edit to the spec file is taken in first; then the clip slips 2 s later.
    let slipped = w.ok(&["edit", "slip", "scene_02", "--by", "2"]);
    assert_eq!(scene(&slipped, "scene_02")["footage"]["in"], 7.0);
    assert_eq!(scene(&slipped, "scene_02")["footage"]["out"], 15.0);
    assert!(w.spec().contains("in: 7.0") && w.spec().contains("out: 15.0"));

    // Times may be frames: 48 frames at 24 a second is 2 s off the head.
    let trimmed = w.ok(&["edit", "trim", "scene_02", "--head", "--by", "48f"]);
    assert_eq!(scene(&trimmed, "scene_02")["footage"]["in"], 9.0);
    assert_eq!(scene(&trimmed, "scene_02")["seconds"], 6.0);

    // The tail grows by half a second.
    let grown = w.ok(&["edit", "trim", "scene_02", "--by", "0.5s"]);
    assert_eq!(scene(&grown, "scene_02")["footage"]["out"], 15.5);

    // The cut between the clip and the next scene moves one second earlier.
    let rolled = w.ok(&["edit", "roll", "scene_02", "--by=-1"]);
    assert_eq!(scene(&rolled, "scene_02")["footage"]["out"], 14.5);

    // Past the end of the 20-second video: refused, and nothing changes.
    let message = w.refused(&["edit", "slip", "scene_02", "--by", "30"]);
    assert!(message.contains("outside its video"), "{message}");
    assert!(w.spec().contains("out: 14.5"));

    // Four edits back, then one forward.
    for _ in 0..4 {
        w.ok(&["undo"]);
    }
    assert_eq!(w.spec(), before);
    let again = w.ok(&["redo"]);
    assert_eq!(scene(&again, "scene_02")["footage"]["in"], 7.0);
    assert_eq!(again["can_redo"], true);
}

#[test]
fn split_delete_and_move_change_the_scene_list() {
    let w = work();
    // Scene 1 lasts 6 s, so 9 s on the timeline is 3 s into the clip.
    let split = w.ok(&["edit", "split", "--at", "9"]);
    let ids: Vec<&str> = split["scenes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        [
            "scene_01",
            "scene_02_a",
            "scene_02_b",
            "scene_03",
            "scene_04"
        ]
    );
    assert_eq!(scene(&split, "scene_02_a")["footage"]["out"], 8.0);
    assert_eq!(scene(&split, "scene_02_b")["footage"]["in"], 8.0);
    assert_eq!(scene(&split, "scene_02_b")["footage"]["out"], 13.0);

    let moved = w.ok(&["edit", "move", "scene_02_b", "--to", "1"]);
    assert_eq!(moved["scenes"][0]["id"], "scene_02_b");

    let deleted = w.ok(&["edit", "delete", "scene_03"]);
    assert_eq!(deleted["scenes"].as_array().unwrap().len(), 4);

    // 25 frames at 24 a second is not a whole number of milliseconds; the project must still
    // open for the next command (it once did not).
    w.ok(&["edit", "trim", "scene_02_a", "--head", "--by", "25f"]);
    let after = w.ok(&["edit", "trim", "scene_02_a", "--by=-7f"]);
    let clip = scene(&after, "scene_02_a");
    let length = clip["footage"]["out"].as_f64().unwrap() - clip["footage"]["in"].as_f64().unwrap();
    assert!(
        (length - clip["seconds"].as_f64().unwrap()).abs() < 0.002,
        "{clip}"
    );
    w.ok(&["undo"]);
    w.ok(&["undo"]);

    let message = w.refused(&["edit", "delete", "no_such_scene"]);
    assert!(message.contains("no_such_scene"), "{message}");
    let message = w.refused(&["edit", "slip", "scene_01", "--by", "1"]);
    assert!(message.contains("not a clip"), "{message}");
    let message = w.refused(&["edit", "trim", "scene_01", "--by", "soon"]);
    assert!(
        message.contains("seconds") && message.contains("frames"),
        "{message}"
    );
}
