#![allow(dead_code)]

use std::path::{Path, PathBuf};

use tempfile::TempDir;
use topslate_core::{Command, Flicks, SceneId};
use topslate_spec::VideoSpec;
use topslate_store::ProjectStore;

pub const PROTO: &str =
    include_str!("../../../topslate-spec/tests/fixtures/prototype.video.spec.md");

pub fn spec() -> VideoSpec {
    VideoSpec::parse(PROTO).unwrap()
}

/// Lengthens or shortens the first seed scene.
pub fn trim(ms: i64) -> Command {
    Command::TrimScene {
        scene: SceneId::new("scene_01"),
        delta: Flicks::from_millis(ms),
    }
}

/// A new project in a temporary folder. Keep the guard alive for the test.
pub fn fresh() -> (TempDir, PathBuf, ProjectStore) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("p.topslate");
    let store = ProjectStore::create(&dir, &spec()).unwrap();
    (tmp, dir, store)
}

pub fn count_files(dir: &Path) -> usize {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .map(|path| if path.is_dir() { count_files(&path) } else { 1 })
        .sum()
}
