//! Hinglish captions from the command line: a Hindi script, stand-in pictures and voices, word
//! timings estimated from the script; the captions written in Roman letters.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use assert_cmd::Command;

const HINDI: &str = include_str!("../../../spec/examples/hindi-explainer.video.spec.md");

fn studio() -> Command {
    let mut command = assert_cmd::cargo::cargo_bin_cmd!("topslate");
    command
        .env(
            "TOPSLATE_FFMPEG_DIR",
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/ffmpeg/out/bin"),
        )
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
    let spec = tmp.path().join("hindi.video.spec.md");
    fs::write(&spec, HINDI).unwrap();
    let project = tmp.path().join("hindi.topslate");
    let made = studio()
        .args([
            "run",
            spec.to_str().unwrap(),
            "--stand-in",
            "--no-transcribe",
            "--no-music",
        ])
        .args(["--preset", "draft-360"])
        .output()
        .unwrap();
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    Work { _tmp: tmp, project }
}

fn render(w: &Work, extra: &[&str]) -> String {
    let output = studio()
        .arg("render")
        .arg(&w.project)
        .args(["--preset", "draft-360"])
        .args(extra)
        .output()
        .unwrap();
    // A silent-voice draft may fail its loudness check; the caption files are written either way.
    let srt = w.project.join("renders/hindi.draft-360.srt");
    assert!(srt.is_file(), "{}", String::from_utf8_lossy(&output.stderr));
    fs::read_to_string(srt).unwrap()
}

/// The words of a caption file, without numbers and times.
fn words(srt: &str) -> Vec<String> {
    srt.lines()
        .filter(|l| !l.trim().is_empty() && !l.contains("-->") && l.parse::<u32>().is_err())
        .flat_map(|l| l.split_whitespace().map(str::to_string).collect::<Vec<_>>())
        .collect()
}

fn devanagari(text: &str) -> bool {
    text.chars().any(|c| ('\u{0900}'..='\u{097F}').contains(&c))
}

#[test]
fn hinglish_captions_are_in_roman_letters_with_the_same_words_and_times_and_are_remembered() {
    let w = work();
    let script = render(&w, &[]);
    assert!(devanagari(&script), "the default is the script as written");

    let roman = render(&w, &["--captions", "hinglish"]);
    assert!(!devanagari(&roman), "{roman}");
    assert!(
        roman.contains("barish") && roman.contains("pani"),
        "{roman}"
    );
    // One Roman word for each word of the script. Each word keeps its timing; the captions break
    // into lines at other places (a Roman word is a different length), but they start and end at
    // the same moments.
    assert_eq!(words(&roman).len(), words(&script).len());
    let times = |srt: &str| -> Vec<String> {
        srt.lines()
            .filter(|l| l.contains("-->"))
            .map(str::to_string)
            .collect()
    };
    let (r, s) = (times(&roman), times(&script));
    let start = |line: &String| line.split(" --> ").next().unwrap().to_string();
    let end = |line: &String| line.split(" --> ").nth(1).unwrap().to_string();
    assert_eq!(start(&r[0]), start(&s[0]));
    assert_eq!(end(r.last().unwrap()), end(s.last().unwrap()));
    let vtt = fs::read_to_string(w.project.join("renders/hindi.draft-360.vtt")).unwrap();
    assert!(!devanagari(&vtt) && vtt.contains("barish"), "{vtt}");

    // Remembered: the next render without the option is still in Roman letters, until `script`.
    assert!(!devanagari(&render(&w, &[])));
    assert!(devanagari(&render(&w, &["--captions", "script"])));
    assert!(devanagari(&render(&w, &[])));
}

#[test]
fn a_projects_own_spellings_win_over_the_rules() {
    let w = work();
    fs::write(
        w.project.join("hinglish.toml"),
        "[words]\n\"बारिश\" = \"baarish\"\n",
    )
    .unwrap();
    let roman = render(&w, &["--captions", "hinglish"]);
    assert!(
        roman.contains("baarish") && !roman.contains(" barish"),
        "{roman}"
    );

    // A spellings file that is not one stops the render and says which file.
    fs::write(w.project.join("hinglish.toml"), "this is not toml [").unwrap();
    let output = studio()
        .arg("render")
        .arg(&w.project)
        .args(["--preset", "draft-360", "--captions", "hinglish"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("hinglish.toml"));
}
