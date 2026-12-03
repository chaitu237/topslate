//! One program at a time works on a project (E17): while `run`, `generate`, `make` or `resume` works
//! on it, a second is refused in words, so the same thing is never made and paid for twice.

use std::path::{Path, PathBuf};
use std::time::Duration;

use assert_cmd::Command;

fn studio() -> Command {
    let mut command = assert_cmd::cargo::cargo_bin_cmd!("topslate");
    command
        .env(
            "TOPSLATE_FFMPEG_DIR",
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/ffmpeg/out/bin"),
        )
        .env("TOPSLATE_KEYCHAIN", "off")
        .timeout(Duration::from_secs(120));
    command
}

fn project(tmp: &Path) -> PathBuf {
    let dir = tmp.join("chai.topslate");
    let out = studio()
        .args(["new"])
        .arg(&dir)
        .args(["--title", "Chai", "--thesis", "Chai is made at dawn."])
        .output()
        .unwrap();
    assert!(out.status.success());
    studio().args(["draft"]).arg(&dir).assert().success();
    dir
}

#[test]
fn a_second_program_on_a_project_being_worked_on_is_refused_in_words() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = project(tmp.path());
    assert!(!topslate_store::is_working(&dir));
    let held = topslate_store::WorkLock::take(&dir).unwrap();
    assert!(topslate_store::is_working(&dir));
    for args in [
        vec!["run", "--stand-in", "--preset", "draft-360"],
        vec!["generate", "--stand-in"],
        vec!["make", "picture", "--prompt", "a cup", "--stand-in"],
        vec!["resume", "--stand-in"],
    ] {
        let mut command = studio();
        command.arg(args[0]).arg(&dir).args(&args[1..]);
        let out = command.output().unwrap();
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "{args:?} ran beside another");
        assert!(
            said.contains("Another program is working on this project"),
            "{args:?}: {said}"
        );
    }
    // Asking a price changes nothing, so it may look meanwhile.
    studio()
        .args(["make"])
        .arg(&dir)
        .args(["picture", "--prompt", "a cup", "--stand-in", "--price-only"])
        .assert()
        .success();
    assert!(
        topslate_store::ProjectStore::open(&dir)
            .unwrap()
            .jobs()
            .unwrap()
            .is_empty(),
        "nothing was made"
    );
    drop(held);
    assert!(!topslate_store::is_working(&dir));
    studio()
        .args(["run"])
        .arg(&dir)
        .args(["--stand-in", "--preset", "draft-360"])
        .assert()
        .success();
}
