//! The desktop app's one door (E2), through the real `topslate` program. These tests live here, in
//! the command-line crate, so that cargo builds the program and hands its path over: a test that
//! builds it itself clobbers the files of the outer build.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use topslate_api::{Answer, Api, ApiError, SpecState};
use topslate_core::Micros;

const SPEC: &str = include_str!("../../topslate-spec/tests/fixtures/prototype.video.spec.md");

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The `topslate` program, built by cargo for this package's tests.
fn studio() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_topslate"))
}

fn api() -> Api {
    // The program is told where the media helper is and not to touch the Keychain, as a launcher would.
    Api::new(studio())
        .with_env(
            "TOPSLATE_FFMPEG_DIR",
            &root().join("tools/ffmpeg/out/bin").to_string_lossy(),
        )
        .with_env("TOPSLATE_KEYCHAIN", "off")
}

/// A project folder made by the real program from the prototype spec.
fn project() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let spec = tmp.path().join("v.video.spec.md");
    fs::write(&spec, SPEC).unwrap();
    let dir = tmp.path().join("p.topslate");
    let made = Command::new(studio())
        .args(["new"])
        .arg(&dir)
        .arg("--spec")
        .arg(&spec)
        .env("TOPSLATE_FFMPEG_DIR", root().join("tools/ffmpeg/out/bin"))
        .env("TOPSLATE_KEYCHAIN", "off")
        .status()
        .unwrap();
    assert!(made.success());
    (tmp, dir)
}

fn arg(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[test]
fn every_command_is_reachable_through_the_api_and_nothing_else_is() {
    let api = api();
    let ours: Vec<String> = api.commands().into_iter().map(|c| c.name).collect();
    // The program's own list of runnable commands.
    let out = Command::new(studio())
        .args(["commands", "--json"])
        .env("TOPSLATE_KEYCHAIN", "off")
        .output()
        .unwrap();
    let list: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let mut theirs = Vec::new();
    fn leaves(commands: &serde_json::Value, prefix: &str, found: &mut Vec<String>) {
        for c in commands.as_array().into_iter().flatten() {
            let path = format!("{prefix}{}", c["name"].as_str().unwrap());
            match c["subcommands"].as_array() {
                Some(subs) if !subs.is_empty() => {
                    leaves(&c["subcommands"], &format!("{path} "), found)
                }
                _ => found.push(path),
            }
        }
    }
    leaves(&list["commands"], "", &mut theirs);
    let mut ours_sorted = ours.clone();
    ours_sorted.sort();
    theirs.sort();
    assert_eq!(ours_sorted, theirs);
    // Servers and prompts are listed, flagged, and refused with a sentence.
    for name in ["chat", "mcp", "key set"] {
        let flagged = api.commands().into_iter().find(|c| c.name == name).unwrap();
        assert!(flagged.terminal_only, "{name}");
        assert!(
            matches!(api.run(name, &[], None), Err(ApiError::NeedsTerminal(_))),
            "{name}"
        );
    }
    // And a name that is not in the list is not run, whatever it says.
    for name in ["rm -rf", "", "status; ls", "../studio"] {
        let refused = api.run(name, &[], None);
        assert!(
            matches!(refused, Err(ApiError::NoSuchCommand(_))),
            "{name:?}: {refused:?}"
        );
    }
}

#[test]
fn an_unapproved_spend_is_stopped_with_its_price_and_nothing_is_spent() {
    let (_tmp, dir) = project();
    let api = api();
    let args = [arg(&dir), "--stand-in=priced".to_string()];
    let Answer::NeedsYes { estimate, message } = api.run("generate", &args, None).unwrap() else {
        panic!("a priced generate with no approval must stop");
    };
    assert!(estimate.0 > 0, "the price is shown");
    assert!(message.contains("approve"), "{message}");
    // Nothing was made and nothing spent.
    let Answer::Done(status) = api.run("status", &[arg(&dir)], None).unwrap() else {
        panic!("status");
    };
    assert!(
        status["jobs"].as_array().is_none_or(Vec::is_empty),
        "{status}"
    );
    // An approval that is too small does not cover it either, and the message says so.
    let small = api.run("generate", &args, Some(Micros(10_000))).unwrap();
    assert!(
        matches!(&small, Answer::NeedsYes { message, .. } if message.contains("more than")),
        "{small:?}"
    );
}

#[test]
fn two_calls_in_a_row_see_a_change_made_between_them() {
    let (_tmp, dir) = project();
    let api = api();
    let before = api.project(&dir).unwrap().scenes[0].millis;
    let trimmed = api
        .run(
            "edit trim",
            &[arg(&dir), "scene_01".into(), "--by".into(), "-1".into()],
            None,
        )
        .unwrap();
    assert!(matches!(trimmed, Answer::Done(_)), "{trimmed:?}");
    let after = api.project(&dir).unwrap().scenes[0].millis;
    assert_eq!(before - after, 1_000, "{before} -> {after}");
}

#[test]
fn a_spec_changed_by_hand_is_reported_and_never_overwritten_by_looking() {
    let (_tmp, dir) = project();
    let api = api();
    assert_eq!(api.project(&dir).unwrap().spec, SpecState::InSync);
    let file = dir.join("video.spec.md");
    let edited = fs::read_to_string(&file)
        .unwrap()
        .replace("01. Sub-Zero", "01. My own title for");
    fs::write(&file, &edited).unwrap();
    let view = api.project(&dir).unwrap();
    assert_eq!(view.spec, SpecState::ChangedOnDisk);
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        edited,
        "looking changed the file"
    );
    // Taking it in is a separate, asked-for step.
    api.take_in_spec(&dir).unwrap();
    let view = api.project(&dir).unwrap();
    assert_eq!(view.spec, SpecState::InSync);
    assert!(
        view.scenes[0].title.contains("My own title"),
        "{:?}",
        view.scenes[0]
    );
}

#[test]
fn a_failure_is_a_sentence_a_creator_can_act_on() {
    let api = api();
    let answer = api
        .run("status", &["/no/such/folder".to_string()], None)
        .unwrap();
    let Answer::Failed { message, .. } = answer else {
        panic!("a folder that is not a project must fail");
    };
    assert!(
        message.to_lowercase().contains("not a project"),
        "{message}"
    );
    for ugly in ["panicked", "Error {", "Os {", "backtrace", "unwrap"] {
        assert!(!message.contains(ugly), "{message}");
    }
    let not_a_project = api.project(Path::new("/no/such/folder"));
    assert!(
        matches!(not_a_project, Err(ApiError::NotAProject(_))),
        "{not_a_project:?}"
    );
}

#[test]
fn the_disk_view_counts_the_projects_files_and_its_cache() {
    let (_tmp, dir) = project();
    let api = api();
    let before = api.disk(&dir).unwrap();
    assert!(before.free_bytes > 0);
    fs::create_dir_all(dir.join("cache/segments")).unwrap();
    fs::write(dir.join("cache/segments/a.mp4"), vec![0_u8; 123_456]).unwrap();
    let after = api.disk(&dir).unwrap();
    assert_eq!(after.cache_bytes - before.cache_bytes, 123_456);
    assert_eq!(after.project_bytes - before.project_bytes, 123_456);
}
