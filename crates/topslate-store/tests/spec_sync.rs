mod common;

use common::fresh;
use topslate_store::{ProjectStore, SpecStatus, StoreError};

#[test]
fn hand_edit_is_reported_then_applied_as_one_undoable_step() {
    let (_tmp, dir, s) = fresh();
    assert_eq!(s.spec_status().unwrap(), SpecStatus::InSync);
    let path = dir.join("video.spec.md");
    let edited = std::fs::read_to_string(&path)
        .unwrap()
        .replace("Inside a sub-zero dry-room lab", "Inside a freezing lab");
    std::fs::write(&path, edited).unwrap();
    drop(s);

    let mut s = ProjectStore::open(&dir).unwrap();
    assert_eq!(s.revision(), 0, "opening must not apply the change");
    assert_eq!(s.spec_status().unwrap(), SpecStatus::ChangedOnDisk);
    s.apply_spec_from_disk().unwrap();
    assert!(
        s.project().sequence.scenes[0]
            .narration
            .starts_with("Inside a freezing lab")
    );
    assert_eq!(s.spec_status().unwrap(), SpecStatus::InSync);
    assert!(s.undo().unwrap());
    assert!(
        s.project().sequence.scenes[0]
            .narration
            .starts_with("Inside a sub-zero")
    );
}

#[test]
fn invalid_or_missing_spec_leaves_the_project_untouched() {
    let (_tmp, dir, s) = fresh();
    let before = s.project().clone();
    drop(s);
    std::fs::write(dir.join("video.spec.md"), "---\ntitle: [broken\n---\n").unwrap();
    let mut s = ProjectStore::open(&dir).unwrap();
    assert!(matches!(
        s.spec_status().unwrap(),
        SpecStatus::InvalidOnDisk(_)
    ));
    assert!(matches!(s.apply_spec_from_disk(), Err(StoreError::Spec(_))));
    assert_eq!(s.project(), &before);
    assert_eq!(s.revision(), 0);
    std::fs::remove_file(dir.join("video.spec.md")).unwrap();
    assert_eq!(s.spec_status().unwrap(), SpecStatus::Missing);
}

#[test]
fn a_change_outside_the_script_is_accepted_without_a_history_entry() {
    let (_tmp, dir, mut s) = fresh();
    let path = dir.join("video.spec.md");
    let edited = std::fs::read_to_string(&path)
        .unwrap()
        .replace("0 14 * * 1,4", "0 9 * * *");
    std::fs::write(&path, edited).unwrap();
    assert_eq!(s.spec_status().unwrap(), SpecStatus::ChangedOnDisk);
    s.apply_spec_from_disk().unwrap();
    assert_eq!(s.spec().front.schedule.cron, "0 9 * * *");
    assert_eq!(s.spec_status().unwrap(), SpecStatus::InSync);
    assert!(!s.can_undo());
    drop(s);
    assert_eq!(
        ProjectStore::open(&dir).unwrap().spec().front.schedule.cron,
        "0 9 * * *"
    );
}

#[test]
fn approval_written_by_hand_survives_a_later_script_edit_as_stale() {
    use topslate_core::{Command, SceneId};
    let (_tmp, dir, mut s) = fresh();
    let mut approved = s.spec().clone();
    approved.approve("producer@example.com", "2026-11-12T10:00:00Z");
    std::fs::write(dir.join("video.spec.md"), approved.to_markdown()).unwrap();
    s.apply_spec_from_disk().unwrap();
    assert!(s.spec().is_approved());
    let rev = s.revision();
    s.apply(
        Command::SetNarration {
            scene: SceneId::new("scene_01"),
            narration: "New.".into(),
        },
        rev,
    )
    .unwrap();
    assert!(
        !s.spec().is_approved(),
        "a script edit must reopen approval"
    );
}

#[test]
fn a_script_edit_never_overwrites_a_hand_edit_nobody_has_accepted() {
    use topslate_core::{Command, SceneId};
    let (_tmp, dir, mut s) = fresh();
    let path = dir.join("video.spec.md");
    let by_hand = std::fs::read_to_string(&path)
        .unwrap()
        .replace("Inside a sub-zero dry-room lab", "Inside a freezing lab");
    std::fs::write(&path, &by_hand).unwrap();
    let rev = s.revision();
    let refused = s.apply(
        Command::SetNarration {
            scene: SceneId::new("scene_02"),
            narration: "Something else.".into(),
        },
        rev,
    );
    assert!(
        matches!(refused, Err(StoreError::SpecChangedOnDisk)),
        "{refused:?}"
    );
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        by_hand,
        "the person's edit must still be in the file"
    );
    assert_eq!(s.revision(), rev, "nothing was applied");

    // Accept the hand edit, and the same command goes through and keeps it.
    s.apply_spec_from_disk().unwrap();
    let rev = s.revision();
    s.apply(
        Command::SetNarration {
            scene: SceneId::new("scene_02"),
            narration: "Something else.".into(),
        },
        rev,
    )
    .unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("Inside a freezing lab") && text.contains("Something else."));

    // A file that is half-edited (cannot be read) is protected the same way.
    std::fs::write(&path, "---\ntitle: [broken\n---\n").unwrap();
    let rev = s.revision();
    assert!(matches!(
        s.apply(
            Command::SetNarration {
                scene: SceneId::new("scene_02"),
                narration: "Third.".into(),
            },
            rev,
        ),
        Err(StoreError::SpecChangedOnDisk)
    ));
}

#[test]
fn the_spec_to_follow_is_a_valid_hand_edit_else_the_one_held_and_nothing_changes() {
    let (_tmp, dir, s) = fresh();
    let path = dir.join("video.spec.md");
    let held = s.spec().clone();
    assert_eq!(s.spec_to_follow().unwrap(), held);
    let original = std::fs::read_to_string(&path).unwrap();
    std::fs::write(
        &path,
        original.replace("Inside a sub-zero dry-room lab", "Inside a freezing lab"),
    )
    .unwrap();
    assert!(
        s.spec_to_follow().unwrap().front.scenes[0]
            .narration
            .starts_with("Inside a freezing lab")
    );
    // Only read: the project still holds its own spec.
    assert_eq!(s.spec(), &held);
    assert_eq!(s.spec_status().unwrap(), SpecStatus::ChangedOnDisk);
    // A file that does not read as a spec leaves the one held.
    std::fs::write(&path, "not a spec").unwrap();
    assert_eq!(s.spec_to_follow().unwrap(), held);
}
