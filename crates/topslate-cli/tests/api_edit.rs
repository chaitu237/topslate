//! Editing in the Studio (E16c), through the door: each edit is the program's own `topslate edit`
//! command, so it equals that command exactly; undo and redo; an edit the file does not allow is
//! refused in words and changes nothing.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use topslate_api::{Api, ApiError, EditOp};

fn studio() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_topslate"))
}

fn helper_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/ffmpeg/out/bin")
}

fn api() -> Api {
    Api::new(studio())
        .with_env("TOPSLATE_FFMPEG_DIR", &helper_dir().to_string_lossy())
        .with_env("TOPSLATE_KEYCHAIN", "off")
}

/// A project with a long first scene (4.8 s) and a short second one.
fn project(tmp: &Path) -> PathBuf {
    api()
        .create_from_idea(
            tmp,
            "One two three four five six seven eight nine ten eleven twelve. Two.",
        )
        .unwrap()
        .dir
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

fn cli(dir: &Path, args: &[&str]) {
    let out = Command::new(studio())
        .arg("edit")
        .arg(dir)
        .args(args)
        .env("TOPSLATE_FFMPEG_DIR", helper_dir())
        .env("TOPSLATE_KEYCHAIN", "off")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn script(dir: &Path) -> String {
    fs::read_to_string(dir.join("video.spec.md")).unwrap()
}

#[test]
fn every_edit_through_the_door_equals_its_studio_edit_command() {
    let tmp = tempfile::tempdir().unwrap();
    let a = project(tmp.path());
    let b = tmp.path().join("copy.topslate");
    copy(&a, &b);
    let api = api();
    api.edit(&a, &EditOp::Split { at_frame: 48 }).unwrap();
    cli(&b, &["split", "--at", "48f"]);
    assert_eq!(script(&a), script(&b), "split");
    api.edit(
        &a,
        &EditOp::Trim {
            scene: "scene_01_b".into(),
            by_frames: -12,
            head: false,
        },
    )
    .unwrap();
    cli(&b, &["trim", "scene_01_b", "--by=-12f"]);
    assert_eq!(script(&a), script(&b), "trim");
    api.edit(
        &a,
        &EditOp::Move {
            scene: "scene_02".into(),
            to: 1,
        },
    )
    .unwrap();
    cli(&b, &["move", "scene_02", "--to", "1"]);
    assert_eq!(script(&a), script(&b), "move");
    api.edit(
        &a,
        &EditOp::Delete {
            scene: "scene_01_a".into(),
        },
    )
    .unwrap();
    cli(&b, &["delete", "scene_01_a"]);
    assert_eq!(script(&a), script(&b), "delete");
}

#[test]
fn undo_and_redo_take_an_edit_back_and_make_it_again() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = project(tmp.path());
    let api = api();
    let before = script(&dir);
    let done = api.edit(&dir, &EditOp::Split { at_frame: 48 }).unwrap();
    assert!(done.can_undo && !done.can_redo);
    let after = script(&dir);
    assert_ne!(before, after);
    let back = api.undo(&dir).unwrap();
    assert!(back.can_redo);
    assert_eq!(script(&dir), before);
    api.redo(&dir).unwrap();
    assert_eq!(script(&dir), after);
}

#[test]
fn an_edit_the_file_does_not_allow_is_refused_in_words_and_changes_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = project(tmp.path());
    let api = api();
    let before = script(&dir);
    // A split must leave at least 1.2 seconds on each side.
    let refused = api.edit(&dir, &EditOp::Split { at_frame: 6 });
    assert!(
        matches!(&refused, Err(ApiError::EditRefused(why)) if why.contains("1.2")),
        "{refused:?}"
    );
    assert_eq!(script(&dir), before);
    // A scene that does not exist.
    assert!(matches!(
        api.edit(
            &dir,
            &EditOp::Delete {
                scene: "nope".into()
            }
        ),
        Err(ApiError::EditRefused(_))
    ));
}
