//! Old files always open, and a file from a newer format is refused rather than misread.

use std::fs;
use std::path::PathBuf;

use topslate_spec::{SpecError, VideoSpec};

fn compat() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/compat")
}

fn prototype() -> String {
    fs::read_to_string(compat().join("v1.0.0-prototype.video.spec.md")).unwrap()
}

fn with_version(version: &str) -> String {
    prototype().replacen(
        "schema_version: \"1.0.0\"",
        &format!("schema_version: \"{version}\""),
        1,
    )
}

#[test]
fn every_frozen_file_opens_and_survives_being_written_and_read_again() {
    let mut seen = 0;
    for entry in fs::read_dir(compat()).unwrap() {
        let path = entry.unwrap().path();
        if !path.to_string_lossy().ends_with(".video.spec.md") {
            continue;
        }
        let text = fs::read_to_string(&path).unwrap();
        let spec = VideoSpec::parse(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let again = VideoSpec::parse(&spec.to_markdown()).unwrap();
        assert_eq!(again, spec, "{}", path.display());
        assert_eq!(again.script_digest(), spec.script_digest());
        seen += 1;
    }
    assert!(seen >= 2, "the frozen files are there");
}

#[test]
fn the_digests_an_approval_depends_on_never_change_for_a_frozen_file() {
    // If these change, every approval recorded in a file written before the change stops counting.
    let spec = VideoSpec::parse(&prototype()).unwrap();
    assert_eq!(
        spec.script_digest().as_str(),
        "1f4f85b2c4b2f3ca22ab93901da22ddaeb2893c06bc30af289ad19084342f9b3",
    );
    assert_eq!(
        spec.brief_digest().as_str(),
        "3ec2910aa07e8d952a187600ec7f28fa29531f12662198491f6e14d3f9bbf082",
    );
}

#[test]
fn any_version_of_the_first_format_and_any_older_or_odd_one_opens() {
    for version in [
        "1.0.0", "1.7.3", "1.99.0", "0.9.0", "0.0.1", "DRAFT", "1", "", "one",
    ] {
        VideoSpec::parse(&with_version(version))
            .unwrap_or_else(|e| panic!("schema_version {version:?}: {e}"));
    }
}

#[test]
fn a_file_from_a_newer_format_is_refused_with_the_version_and_what_to_do() {
    for version in ["2.0.0", "2.1.0", "10.0.0", "3"] {
        let error = VideoSpec::parse(&with_version(version)).unwrap_err();
        assert_eq!(
            error,
            SpecError::NewerFormat(version.to_string()),
            "{version}"
        );
        let text = error.to_string();
        assert!(
            text.contains(version) && text.contains("newer") && text.contains("update"),
            "{text}"
        );
    }
}
