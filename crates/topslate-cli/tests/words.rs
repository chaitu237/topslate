//! `topslate transcribe`, `topslate transcript` and `topslate cut` (D5), end to end, with the stand-in
//! recogniser (it "hears" the word `word` at a steady pace; nothing is called and nothing is spent).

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
        (out.status.code().unwrap(), answer, said)
    }

    fn ok(&self, args: &[&str]) -> Value {
        let (code, answer, said) = self.run(args);
        assert_eq!(code, 0, "{args:?}: {answer} {said}");
        answer
    }

    fn refused(&self, args: &[&str]) -> String {
        let (code, answer, _) = self.run(args);
        assert_eq!(code, 2, "{args:?}: {answer}");
        answer["error"]["message"].as_str().unwrap().to_string()
    }
}

/// A project whose only scene is a clip of a 30-second video with sound, from 2 s to 22 s.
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

const HEAR: [&str; 4] = [
    "transcribe",
    "--stand-in",
    "--recogniser",
    "stand-in-recogniser",
];

#[test]
fn the_words_are_heard_listed_with_numbers_and_cut_as_one_undoable_edit() {
    let w = work();
    // Before anything is heard, the list says what to do.
    let message = w.refused(&["transcript"]);
    assert!(message.contains("topslate transcribe"), "{message}");
    let message = w.refused(&["cut", "--fillers"]);
    assert!(message.contains("topslate transcribe"), "{message}");

    let heard = w.ok(&HEAR);
    assert_eq!(heard["videos"][0]["name"], "talk.mp4");
    let in_file = heard["videos"][0]["words"].as_u64().unwrap();
    assert!(in_file > 20, "{heard}");
    assert_eq!(heard["spent"], 0);
    // Again: nothing is heard twice.
    let again = w.ok(&HEAR);
    assert_eq!(
        (again["made"].as_u64(), again["reused"].as_u64()),
        (Some(0), Some(1))
    );

    // The words of the clip (2 s to 22 s of the file), numbered from 1 along the timeline.
    let list = w.ok(&["transcript"]);
    let words = list["words"].as_array().unwrap();
    assert!(
        words.len() as u64 > 10 && (words.len() as u64) < in_file,
        "{}",
        words.len()
    );
    assert_eq!(words[0]["number"], 1);
    assert_eq!(words[0]["scene"], "scene_01");
    assert_eq!(words[0]["word"], "word");
    assert!(words[0]["start"].as_f64().unwrap() < 0.5);
    let (sixth, ninth) = (&words[5], &words[8]);

    // Words 6 to 8 go: one edit, the video is shorter by exactly what was removed. (Words 3 to 5
    // would leave a first piece of 0.8 s, shorter than a scene may be, so that cut is kept back.)
    let message = w.refused(&["cut", "--words", "3-5"]);
    assert!(message.contains("1.2"), "{message}");
    let before = list["seconds"].as_f64().unwrap();
    let cut = w.ok(&["cut", "--words", "6-8"]);
    let removed = cut["removed_seconds"].as_f64().unwrap();
    assert!(removed > 0.0);
    assert_eq!(cut["removed"].as_array().unwrap().len(), 1);
    assert_eq!(cut["removed"][0]["words"], serde_json::json!([6, 7, 8]));
    assert!(
        (cut["seconds"].as_f64().unwrap() - (before - removed)).abs() < 0.002,
        "{cut}"
    );
    let after = w.ok(&["transcript"]);
    let left = after["words"].as_array().unwrap();
    assert_eq!(left.len(), words.len() - 3);
    // What was word 9 is now word 6, and starts where word 6 started (the stand-in's words touch).
    assert!(
        (left[5]["start"].as_f64().unwrap() - sixth["start"].as_f64().unwrap()).abs() < 0.002,
        "{} against {}",
        left[5],
        sixth
    );
    assert_eq!(left[5]["source_start"], ninth["source_start"]);

    // One undo brings every word back.
    w.ok(&["undo"]);
    assert_eq!(w.ok(&["transcript"])["words"], list["words"]);
}

#[test]
fn a_cut_says_plainly_when_there_is_nothing_to_cut_or_the_request_is_wrong() {
    let w = work();
    w.ok(&HEAR);
    // The stand-in's words have no pauses between them and none is a filler.
    let message = w.refused(&["cut", "--fillers", "--pauses-over", "0.8"]);
    assert!(message.contains("nothing to cut"), "{message}");
    let message = w.refused(&["cut", "--words", "900-950"]);
    assert!(message.contains("numbered 1 to"), "{message}");
    let message = w.refused(&["cut", "--words", "five"]);
    assert!(message.contains("120-145"), "{message}");
    let message = w.refused(&["cut"]);
    assert!(
        message.contains("--words") && message.contains("--fillers"),
        "{message}"
    );
}

/// What `topslate transcribe` answered, and its exit code. The keychain is off, as in every test here.
fn transcribe_answer(project: &Path, args: &[&str], whisper: Option<&str>) -> (i32, String) {
    let mut command = studio();
    if let Some(path) = whisper {
        command.env("TOPSLATE_WHISPER_CLI", path);
    }
    let mut all = vec!["--json", "transcribe", project.to_str().unwrap()];
    all.extend(args);
    let out = command.args(&all).output().unwrap();
    let answer = String::from_utf8_lossy(&out.stdout).into_owned();
    let said = String::from_utf8_lossy(&out.stderr).into_owned();
    (out.status.code().unwrap_or(1), format!("{answer}\n{said}"))
}

#[test]
fn the_local_recogniser_does_not_ask_for_a_gemini_key() {
    let w = work();
    // No `--stand-in` and no `--recogniser`: the default is the local one (`whisper-small`).
    // Point it at a program that is not there, so nothing is heard. The refusal must be about
    // that program, not about a cloud key the local path never uses.
    let (code, message) = transcribe_answer(&w.project, &[], Some("/no/such/whisper-cli"));
    assert_ne!(code, 0, "{message}");
    assert!(
        !message.contains("No Gemini API key"),
        "a local recogniser asked for a cloud key: {message}"
    );
    assert!(
        message.contains("whisper-cli is not installed"),
        "{message}"
    );
}

#[test]
fn the_providers_own_recogniser_still_needs_the_stored_key() {
    let w = work();
    let (code, message) = transcribe_answer(&w.project, &["--recogniser", "default"], None);
    assert_eq!(code, 1, "{message}");
    assert!(message.contains("No Gemini API key"), "{message}");
}
