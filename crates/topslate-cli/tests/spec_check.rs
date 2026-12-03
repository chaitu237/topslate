//! `topslate spec check`, the published format (`spec/`), and the promise that old files open.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::Duration;

use assert_cmd::Command;
use serde_json::Value;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn studio() -> Command {
    let mut command = assert_cmd::cargo::cargo_bin_cmd!("topslate");
    command
        .env("TOPSLATE_FFMPEG_DIR", root().join("tools/ffmpeg/out/bin"))
        .env("TOPSLATE_KEYCHAIN", "off")
        .timeout(Duration::from_secs(300));
    command
}

fn examples() -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(root().join("spec/examples"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with(".video.spec.md"))
        .collect();
    found.sort();
    found
}

fn check(file: &Path) -> Output {
    studio()
        .args(["spec", "check", "--json"])
        .arg(file)
        .output()
        .unwrap()
}

fn report(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).unwrap_or_else(|e| {
        panic!(
            "not one JSON value ({e}): {}",
            String::from_utf8_lossy(&output.stdout)
        )
    })
}

fn message(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).to_string()
}

/// A spec file in a folder of its own, made from an example with one change.
fn changed(from: &str, old: &str, new: &str) -> (tempfile::TempDir, PathBuf) {
    let text = fs::read_to_string(root().join("spec/examples").join(from)).unwrap();
    assert!(text.contains(old), "{old}");
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("changed.video.spec.md");
    fs::write(&file, text.replacen(old, new, 1)).unwrap();
    (dir, file)
}

#[test]
fn there_are_five_examples_two_of_them_hindi_and_marathi_and_all_check_clean() {
    let all = examples();
    assert!(all.len() >= 5, "{all:?}");
    let devanagari = |name: &str| {
        let text = fs::read_to_string(
            all.iter()
                .find(|p| p.to_string_lossy().contains(name))
                .unwrap(),
        )
        .unwrap();
        text.chars().any(|c| ('\u{0900}'..='\u{097F}').contains(&c))
    };
    assert!(devanagari("hindi") && devanagari("marathi"));
    for file in &all {
        let output = check(file);
        assert!(
            output.status.success(),
            "{}: {}",
            file.display(),
            message(&output)
        );
        let value = report(&output);
        assert_eq!(value["valid"], true, "{}", file.display());
        assert!(value["scenes"].as_u64().unwrap() >= 1);
        assert!(value["seconds"].as_f64().unwrap() > 1.0);
        assert_eq!(
            value["warnings"].as_array().unwrap().len(),
            0,
            "{}: {value}",
            file.display()
        );
        assert_eq!(value["approved"], false);
    }
    // Reading a file changes nothing, and makes no project.
    let before = fs::read(&all[0]).unwrap();
    check(&all[0]);
    assert_eq!(fs::read(&all[0]).unwrap(), before);
    assert!(
        !all[0]
            .with_extension("")
            .with_extension("topslate")
            .exists()
    );
}

#[test]
fn every_example_and_every_frozen_old_file_makes_two_videos_with_stand_ins() {
    let mut files = examples();
    for entry in fs::read_dir(root().join("crates/topslate-spec/tests/compat")).unwrap() {
        let path = entry.unwrap().path();
        if path.to_string_lossy().ends_with(".video.spec.md") {
            files.push(path);
        }
    }
    for file in files {
        let dir = tempfile::tempdir().unwrap();
        let copy = dir.path().join(file.file_name().unwrap());
        fs::copy(&file, &copy).unwrap();
        let output = studio()
            .args(["run", "--stand-in", "--json", "--preset", "draft-360"])
            .arg(&copy)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}: {}",
            file.display(),
            message(&output)
        );
        let value = report(&output);
        assert!(
            value["renders"][0]["passed"] == true,
            "{}: {value}",
            file.display()
        );
    }
}

#[test]
fn files_that_cannot_be_used_are_refused_with_exit_code_2_and_the_reason() {
    let cases = [
        (
            "minimal.video.spec.md",
            "creator_thesis: \"Bread rises because yeast eats sugar and fills the dough with gas that has nowhere to go.\"",
            "creator_thesis: \"too short\"",
            "15 characters",
        ),
        (
            "explainer-english.video.spec.md",
            "id: \"scene_02\"",
            "id: \"scene_01\"",
            "scene_01",
        ),
        (
            "minimal.video.spec.md",
            "schema_version: \"1.0.0\"",
            "schema_version: \"2.0.0\"",
            "newer",
        ),
        ("minimal.video.spec.md", "fps: 24", "fps: 23", "23"),
        (
            "minimal.video.spec.md",
            "Yeast is a tiny living thing.",
            "Yeast is a tiny living thing 🚀.",
            "draw",
        ),
        (
            "minimal.video.spec.md",
            "scenes:\n",
            "scenes: []\nold_scenes:\n",
            "scene",
        ),
    ];
    for (from, old, new, word) in cases {
        let (_dir, file) = changed(from, old, new);
        let output = check(&file);
        assert_eq!(
            output.status.code(),
            Some(2),
            "{word}: {}",
            message(&output)
        );
        assert!(
            message(&output).contains(word),
            "{word}: {}",
            message(&output)
        );
    }
    let nothing = studio()
        .args(["spec", "check", "/no/such/file.video.spec.md"])
        .output()
        .unwrap();
    assert_eq!(nothing.status.code(), Some(2));
    let (dir, _) = changed("minimal.video.spec.md", "---", "--");
    let broken = studio()
        .args(["spec", "check"])
        .arg(dir.path().join("changed.video.spec.md"))
        .output()
        .unwrap();
    assert_eq!(broken.status.code(), Some(2));
    assert!(
        message(&broken).contains("front matter"),
        "{}",
        message(&broken)
    );
}

#[test]
fn things_that_work_but_may_not_be_what_was_meant_are_warnings_and_notes_not_errors() {
    let (_d, file) = changed(
        "minimal.video.spec.md",
        "camera_rig: \"default\"",
        "camera_rig: \"sideways\"",
    );
    let value = report(&check(&file));
    assert_eq!(value["valid"], true);
    assert!(
        value["warnings"][0].as_str().unwrap().contains("sideways"),
        "{value}"
    );

    let (_d, file) = changed(
        "minimal.video.spec.md",
        "primary_aspect_ratio: \"16:9\"",
        "primary_aspect_ratio: \"4:3\"",
    );
    let value = report(&check(&file));
    assert_eq!(
        value["valid"], true,
        "the program opens it, as it always has"
    );
    assert!(
        value["warnings"][0].as_str().unwrap().contains("4:3"),
        "{value}"
    );

    let (_d, file) = changed(
        "minimal.video.spec.md",
        "recipe_ref:",
        "my_own_key: 1\nrecipe_ref:",
    );
    let value = report(&check(&file));
    assert_eq!(value["valid"], true);
    assert!(
        value["notes"][0].as_str().unwrap().contains("my_own_key"),
        "{value}"
    );

    let (_d, file) = changed(
        "minimal.video.spec.md",
        "schema_version: \"1.0.0\"",
        "schema_version: \"1.4.2\"",
    );
    let value = report(&check(&file));
    assert_eq!(value["schema_version"], "1.4.2");
    assert_eq!(value["warnings"].as_array().unwrap().len(), 0);

    let (_d, file) = changed(
        "minimal.video.spec.md",
        "narration: \"Yeast",
        "narration: \"\"\n    old: \"Yeast",
    );
    let value = report(&check(&file));
    assert!(
        value["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w.as_str().unwrap().contains("no narration")),
        "{value}"
    );
}

#[test]
fn the_published_schema_and_the_program_describe_the_same_front_matter() {
    let schema: Value = serde_json::from_str(
        &fs::read_to_string(root().join("spec/video.spec.schema.json")).unwrap(),
    )
    .unwrap();
    let spec = topslate_spec::VideoSpec::from_brief("T", "t", "A thesis that is long enough.", "p")
        .unwrap();
    let made = serde_json::to_value(&spec.front).unwrap();
    let names =
        |value: &Value| -> Vec<String> { value.as_object().unwrap().keys().cloned().collect() };
    let required = |schema: &Value| -> Vec<String> {
        schema["required"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|v| v.as_str().unwrap().to_string())
            .collect()
    };
    let level = |value: &Value, schema: &Value, at: &str| {
        let properties = names(&schema["properties"]);
        // Everything the program writes, the schema names; everything the schema requires, the program writes.
        for key in names(value) {
            assert!(
                properties.contains(&key),
                "{at}.{key} is written by the program but not in the schema"
            );
        }
        for key in required(schema) {
            assert!(
                names(value).contains(&key),
                "{at}.{key} is required by the schema but the program does not write it"
            );
            assert!(
                properties.contains(&key),
                "{at}.{key} is required but not described"
            );
        }
    };
    level(&made, &schema, "front matter");
    for part in ["schedule", "human_approval", "render"] {
        level(&made[part], &schema["properties"][part], part);
    }
    level(
        &made["scenes"][0],
        &schema["properties"]["scenes"]["items"],
        "scenes[0]",
    );
    // The program's own limits are the schema's.
    assert_eq!(schema["properties"]["creator_thesis"]["minLength"], 15);
    assert_eq!(
        schema["properties"]["scenes"]["items"]["properties"]["duration_sec"]["minimum"],
        1.2
    );
    assert_eq!(
        schema["properties"]["scenes"]["items"]["properties"]["duration_sec"]["maximum"],
        600
    );
}
