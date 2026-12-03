mod common;

use common::{fresh, spec, trim};
use topslate_core::{Command, EditError, Flicks, SceneId};
use topslate_store::{ProjectStore, StoreError};

#[test]
fn create_then_reopen_restores_state() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("Battery film é 日本.topslate");
    let mut s = ProjectStore::create(&dir, &spec()).unwrap();
    for sub in ["media", "cache", "renders", "logs"] {
        assert!(dir.join(sub).is_dir());
    }
    let r1 = s.apply(trim(700), 0).unwrap();
    assert_eq!(r1, 1);
    drop(s);
    let s2 = ProjectStore::open(&dir).unwrap();
    assert_eq!(s2.revision(), 1);
    assert_eq!(
        s2.project().sequence.scenes[0].duration,
        Flicks::from_millis(6_700)
    );
}

#[test]
fn undo_and_redo_survive_a_restart() {
    let (_tmp, dir, mut s) = fresh();
    let original = s.project().clone();
    s.apply(trim(700), 0).unwrap();
    s.apply(
        Command::SetNarration {
            scene: SceneId::new("scene_02"),
            narration: "Changed.".into(),
        },
        1,
    )
    .unwrap();
    drop(s);
    let mut s = ProjectStore::open(&dir).unwrap();
    assert!(s.can_undo() && !s.can_redo());
    assert!(s.undo().unwrap());
    assert!(s.undo().unwrap());
    assert!(!s.undo().unwrap());
    assert_eq!(s.project(), &original);
    drop(s);
    let mut s = ProjectStore::open(&dir).unwrap();
    assert!(s.redo().unwrap());
    assert_eq!(
        s.project().sequence.scenes[0].duration,
        Flicks::from_millis(6_700)
    );
}

#[test]
fn a_new_edit_after_undo_discards_the_redo_branch() {
    let (_tmp, _dir, mut s) = fresh();
    s.apply(trim(700), 0).unwrap();
    s.undo().unwrap();
    s.apply(trim(300), s.revision()).unwrap();
    assert!(!s.can_redo());
    assert!(!s.redo().unwrap());
}

#[test]
fn failed_edit_changes_nothing() {
    let (_tmp, _dir, mut s) = fresh();
    let err = s
        .apply(
            Command::DeleteScene {
                scene: SceneId::new("nope"),
            },
            0,
        )
        .unwrap_err();
    assert!(matches!(err, StoreError::Edit(EditError::SceneNotFound(_))));
    assert_eq!(s.revision(), 0);
    assert!(!s.can_undo());
}

#[test]
fn script_edits_rewrite_the_spec_file_and_fine_edits_do_not() {
    let (_tmp, dir, mut s) = fresh();
    let read = || std::fs::read_to_string(dir.join("video.spec.md")).unwrap();
    let before = read();
    s.apply(trim(700), 0).unwrap();
    assert_eq!(read(), before);
    s.apply(
        Command::SetNarration {
            scene: SceneId::new("scene_01"),
            narration: "Rewritten.".into(),
        },
        1,
    )
    .unwrap();
    assert!(read().contains("Rewritten."));
    assert_eq!(s.spec().front.scenes[0].narration, "Rewritten.");
    s.undo().unwrap();
    assert!(!read().contains("Rewritten."));
}

#[test]
fn create_refuses_an_existing_folder_and_open_refuses_a_non_project() {
    let tmp = tempfile::tempdir().unwrap();
    assert!(matches!(
        ProjectStore::create(tmp.path(), &spec()),
        Err(StoreError::AlreadyExists(_))
    ));
    assert!(matches!(
        ProjectStore::open(tmp.path()),
        Err(StoreError::NotAProject(_))
    ));
    assert!(
        !tmp.path().join("project.db").exists(),
        "a failed open must not create a database"
    );
}
