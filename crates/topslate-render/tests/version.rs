//! Encoded scenes are kept between exports under a key that includes COMPOSITOR_VERSION.
//! This fails when the code or the fonts that draw a frame change, until the version is
//! bumped, so an old piece can never be joined into a new video.

use std::fs;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

/// The version and the fingerprint of the sources it was set for. To fix a failure: bump
/// `COMPOSITOR_VERSION` in `src/lib.rs`, run this test again (the hash changes with the
/// number), and put the new number and the hash it prints here.
const KNOWN: (u32, &str) = (
    6,
    "2afb8d8170d9256ea4e7ead5cb6afab6c8f08d0b731c29a6e0a42a64feeac1a6",
);

fn files(dir: &Path, found: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            files(&path, found);
        } else if matches!(
            path.extension().and_then(|e| e.to_str()),
            Some("rs" | "ttf" | "txt")
        ) {
            found.push(path);
        }
    }
}

#[test]
fn the_compositor_version_is_bumped_when_what_draws_a_frame_changes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut found = Vec::new();
    files(&root.join("src"), &mut found);
    files(&root.join("../../assets/fonts"), &mut found);
    let mut hash = Sha256::new();
    for path in &found {
        let name = path
            .strip_prefix(root)
            .unwrap_or(path)
            .to_string_lossy()
            .into_owned();
        hash.update(name.as_bytes());
        hash.update(fs::read(path).unwrap());
    }
    let now: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(
        (topslate_render::COMPOSITOR_VERSION, now.as_str()),
        KNOWN,
        "what draws a frame changed. Bump COMPOSITOR_VERSION, run this test again, and set \
         KNOWN to the version and hash it then prints. Now: ({}, \"{now}\")",
        topslate_render::COMPOSITOR_VERSION
    );
}
