//! D2: a scene can be a clip of the creator's own footage, with in and out points.

use std::fs;
use std::path::PathBuf;

use topslate_core::{AssetHash, Flicks, Project};
use topslate_spec::{FootageSpec, SpecError, VideoSpec, no_files};

const PROTO: &str = include_str!("fixtures/prototype.video.spec.md");

fn talk() -> AssetHash {
    AssetHash::parse(&"a".repeat(64)).unwrap()
}

/// The project has one imported video, `talk.mp4`, 60 seconds long.
fn files(name: &str) -> Result<(AssetHash, Flicks), String> {
    if name == "talk.mp4" {
        Ok((talk(), Flicks::from_millis(60_000)))
    } else {
        Err(format!("`{name}` is not in the project"))
    }
}

/// The prototype with its second scene made a clip of `talk.mp4` from 12.5 s to 20.5 s.
fn mixed(edit: impl FnOnce(&mut FootageSpec)) -> String {
    let mut spec = VideoSpec::parse(PROTO).unwrap();
    spec.front.schema_version = "1.1.0".to_string();
    let scene = &mut spec.front.scenes[1];
    scene.duration_sec = 8.0;
    let mut footage = FootageSpec {
        file: "talk.mp4".to_string(),
        in_sec: 12.5,
        out_sec: 20.5,
        reframe: Vec::new(),
    };
    edit(&mut footage);
    scene.footage = Some(footage);
    spec.to_markdown()
}

fn bad_footage(result: Result<impl std::fmt::Debug, SpecError>, scene: &str, says: &str) {
    match result {
        Err(SpecError::BadFootage {
            scene: named,
            reason,
        }) => {
            assert_eq!(named, scene);
            assert!(reason.contains(says), "{reason}");
        }
        other => panic!("expected the footage of `{scene}` to be refused, got {other:?}"),
    }
}

#[test]
fn a_spec_mixing_a_made_scene_and_a_footage_scene_converts_both_ways_with_nothing_lost() {
    let text = mixed(|_| {});
    assert!(
        text.contains("footage:\n    file: talk.mp4\n    in: 12.5\n    out: 20.5\n"),
        "the written form:\n{text}"
    );
    let spec = VideoSpec::parse(&text).unwrap();
    let project: Project = spec.new_project(&files).unwrap();

    let made = &project.sequence.scenes[0];
    assert!(made.footage.is_none());
    let clip = &project.sequence.scenes[1];
    let footage = clip.footage.as_ref().expect("the second scene is footage");
    assert_eq!(footage.file, "talk.mp4");
    assert_eq!(footage.asset, talk());
    assert_eq!(footage.source_in, Flicks::from_millis(12_500));
    assert_eq!(clip.duration, Flicks::from_millis(8_000), "out minus in");
    assert_eq!(clip.target_duration, Flicks::from_millis(8_000));

    // Back to the file: the same text, and the same project again.
    let mut written = VideoSpec::parse(PROTO).unwrap();
    written.update_from_project(&project);
    written.front.schema_version = spec.front.schema_version.clone();
    assert_eq!(written.front.scenes, spec.front.scenes);
    let again = VideoSpec::parse(&written.to_markdown()).unwrap();
    assert_eq!(again.new_project(&files).unwrap(), project);
}

#[test]
fn writing_back_a_footage_scene_marks_the_file_as_format_1_1() {
    let spec = VideoSpec::parse(&mixed(|_| {})).unwrap();
    let project = spec.new_project(&files).unwrap();
    let mut old = VideoSpec::parse(PROTO).unwrap();
    assert_eq!(old.front.schema_version, "1.0.0");
    old.update_from_project(&project);
    assert_eq!(old.front.schema_version, "1.1.0");
}

#[test]
fn an_in_point_after_the_out_point_is_refused_naming_the_scene() {
    let text = mixed(|f| {
        f.in_sec = 21.0;
        f.out_sec = 20.5;
    });
    bad_footage(VideoSpec::parse(&text), "scene_02", "before");
}

#[test]
fn a_clip_outside_the_scene_limits_or_unlike_its_length_is_refused_naming_the_scene() {
    // Shorter than 1.2 seconds.
    bad_footage(
        VideoSpec::parse(&mixed(|f| f.out_sec = 13.0)),
        "scene_02",
        "1.2",
    );
    // A negative in point.
    bad_footage(
        VideoSpec::parse(&mixed(|f| f.in_sec = -1.0)),
        "scene_02",
        "in",
    );
    // `duration_sec` says 8 s, the clip is 6 s.
    bad_footage(
        VideoSpec::parse(&mixed(|f| f.out_sec = 18.5)),
        "scene_02",
        "duration_sec",
    );
}

#[test]
fn an_out_point_past_the_end_of_the_file_is_refused_naming_the_scene() {
    let spec = VideoSpec::parse(&mixed(|f| {
        f.in_sec = 55.0;
        f.out_sec = 63.0;
    }))
    .unwrap();
    bad_footage(spec.new_project(&files), "scene_02", "60.0");
}

#[test]
fn a_missing_file_is_refused_naming_the_scene() {
    let spec = VideoSpec::parse(&mixed(|f| f.file = "holiday.mov".to_string())).unwrap();
    bad_footage(spec.new_project(&files), "scene_02", "holiday.mov");
    let current = VideoSpec::parse(PROTO)
        .unwrap()
        .new_project(&no_files)
        .unwrap();
    bad_footage(
        spec.to_replace_script(&current, &files),
        "scene_02",
        "holiday.mov",
    );
    // With no files at all, as when a project is first made.
    let named = VideoSpec::parse(&mixed(|_| {})).unwrap();
    bad_footage(named.new_project(&no_files), "scene_02", "talk.mp4");
}

#[test]
fn every_existing_example_and_golden_spec_opens_and_is_written_back_unchanged() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut seen = 0;
    for folder in [
        "spec/examples",
        "samples",
        "crates/topslate-spec/tests/compat",
        "crates/topslate-spec/tests/fixtures",
        "crates/topslate-store/tests/fixtures/v1",
    ] {
        for entry in fs::read_dir(root.join(folder)).unwrap() {
            let path = entry.unwrap().path();
            if !path.to_string_lossy().ends_with("spec.md") {
                continue;
            }
            let text = fs::read_to_string(&path).unwrap();
            let spec =
                VideoSpec::parse(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let project = spec
                .new_project(&no_files)
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let mut back = spec.clone();
            back.update_from_project(&project);
            assert_eq!(back, spec, "{}", path.display());
            assert!(
                !back.to_markdown().contains("footage"),
                "{}",
                path.display()
            );
            seen += 1;
        }
    }
    assert!(seen >= 10, "found {seen} spec files");
}

#[test]
fn a_clip_whose_points_are_not_whole_milliseconds_is_written_as_a_file_that_opens_again() {
    use topslate_core::Fps;
    // Found by hand in D4: a head trim of 25 frames at 24 a second (1.041666… s) wrote a
    // `duration_sec` one millisecond away from `out` minus `in`, and the project stopped opening.
    let spec = VideoSpec::parse(&mixed(|_| {})).unwrap();
    let mut project = spec.new_project(&files).unwrap();
    for frames in [1, 7, 25, 31, 1_001] {
        let cut = Flicks::from_frames(frames, Fps::F24);
        let clip = &mut project.sequence.scenes[1];
        clip.footage.as_mut().unwrap().source_in = Flicks::from_millis(12_500) + cut;
        clip.duration = Flicks::from_millis(8_000) - Flicks::from_frames(frames / 7, Fps::F30);
        clip.target_duration = clip.duration;
        let mut written = spec.clone();
        written.update_from_project(&project);
        let again = VideoSpec::parse(&written.to_markdown())
            .unwrap_or_else(|e| panic!("{frames} frames: {e}\n{}", written.to_markdown()));
        let scene = &again.front.scenes[1];
        let footage = scene.footage.as_ref().unwrap();
        assert!(
            (scene.duration_sec - (footage.out_sec - footage.in_sec)).abs() < 1e-9,
            "{frames} frames: {} against {} to {}",
            scene.duration_sec,
            footage.in_sec,
            footage.out_sec
        );
    }
}
