mod common;

use common::{count_files, fresh};
use topslate_core::{Command, SceneId};
use topslate_store::{AssetOrigin, StoreError};

#[test]
fn import_is_content_addressed_and_idempotent() {
    let (tmp, dir, mut s) = fresh();
    let src = tmp.path().join("clip one.bin");
    std::fs::write(&src, vec![7u8; 300_000]).unwrap(); // spans several 64 KiB chunks
    let origin = |p: &str| AssetOrigin::Imported {
        original_path: p.to_string(),
    };
    let h1 = s.import_asset(&src, origin("first")).unwrap();
    let h2 = s.import_asset(&src, origin("again")).unwrap();
    assert_eq!(h1, h2);
    let stored = s.asset_path(&h1).unwrap();
    assert!(stored.starts_with(dir.join("media")));
    assert_eq!(std::fs::read(&stored).unwrap().len(), 300_000);
    assert_eq!(count_files(&dir.join("media")), 1, "no leftovers");
}

#[test]
fn the_hash_is_the_sha256_of_the_bytes() {
    let (tmp, _dir, mut s) = fresh();
    let src = tmp.path().join("abc.txt");
    std::fs::write(&src, b"abc").unwrap();
    let hash = s
        .import_asset(
            &src,
            AssetOrigin::Imported {
                original_path: "x".into(),
            },
        )
        .unwrap();
    assert_eq!(
        hash.as_str(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn failed_import_leaves_nothing_behind() {
    let (_tmp, dir, mut s) = fresh();
    let err = s.import_asset(
        &dir.join("does-not-exist.mp4"),
        AssetOrigin::Imported {
            original_path: "x".into(),
        },
    );
    assert!(matches!(err, Err(StoreError::Io(_))));
    assert_eq!(count_files(&dir.join("media")), 0);
}

#[test]
fn an_unknown_hash_has_no_path() {
    let (_tmp, _dir, s) = fresh();
    let unknown = topslate_core::AssetHash::parse(&"0".repeat(64)).unwrap();
    assert!(s.asset_path(&unknown).is_none());
}

#[test]
fn snapshot_restore_is_undoable_and_summarised() {
    let (_tmp, _dir, mut s) = fresh();
    let snap = s.create_snapshot("v1 · first cut").unwrap();
    s.apply(
        Command::SetCamera {
            scene: SceneId::new("scene_02"),
            camera_rig: "birds_eye_18mm".into(),
        },
        0,
    )
    .unwrap();
    assert_eq!(s.snapshots().unwrap()[0].summary, "1 camera change");
    s.restore_snapshot(&snap.id).unwrap();
    assert_eq!(s.project().sequence.scenes[1].camera_rig, "closeup_85mm");
    assert!(s.undo().unwrap());
    assert_eq!(s.project().sequence.scenes[1].camera_rig, "birds_eye_18mm");
}

#[test]
fn restoring_an_unknown_snapshot_is_an_error() {
    let (_tmp, _dir, mut s) = fresh();
    assert!(matches!(
        s.restore_snapshot("nope"),
        Err(StoreError::SnapshotNotFound(_))
    ));
}

#[test]
fn the_same_bytes_from_two_sources_keep_both_provenance_records() {
    let (tmp, _dir, mut s) = fresh();
    let src = tmp.path().join("picture.bin");
    std::fs::write(&src, b"identical bytes").unwrap();
    let generated = |provider: &str| AssetOrigin::Generated {
        provider: provider.into(),
        model: "m".into(),
        prompt_version: "image.v1".into(),
    };
    let hash = s.import_asset(&src, generated("one")).unwrap();
    s.import_asset(&src, generated("two")).unwrap();
    s.import_asset(&src, generated("two")).unwrap(); // the same source again adds nothing
    let origins = s.asset_origins(&hash).unwrap();
    assert_eq!(origins, vec![generated("one"), generated("two")]);
}
