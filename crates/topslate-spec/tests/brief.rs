//! A spec made from a brief: title, topic and thesis, with one placeholder scene.

use topslate_spec::{SpecError, VideoSpec, no_files};

fn brief() -> Result<VideoSpec, SpecError> {
    VideoSpec::from_brief(
        "Solid-state batteries",
        "solid-state batteries",
        "Stack pressure, not chemistry, is the real bottleneck.",
        "proj_test_0001",
    )
}

#[test]
fn a_brief_makes_a_valid_spec_that_survives_a_round_trip() {
    let spec = brief().unwrap();
    assert_eq!(spec.front.title, "Solid-state batteries");
    assert_eq!(spec.front.topic.as_deref(), Some("solid-state batteries"));
    assert_eq!(spec.front.project_id, "proj_test_0001");
    assert_eq!(
        spec.front.scenes.len(),
        1,
        "a project always has at least one scene"
    );
    assert_eq!(spec.front.scenes[0].narration, "");
    assert_eq!(spec.front.target_platforms, ["youtube"]);

    let again = VideoSpec::parse(&spec.to_markdown()).unwrap();
    assert_eq!(again, spec);
    // The placeholder script makes a project that opens, and the brief and
    // script digests are both defined.
    assert_eq!(
        again.new_project(&no_files).unwrap().sequence.scenes.len(),
        1
    );
    assert_ne!(spec.brief_digest(), spec.script_digest());
}

#[test]
fn a_thin_brief_is_refused_with_the_reason() {
    let short = VideoSpec::from_brief("T", "t", "too short", "p");
    assert_eq!(short.unwrap_err(), SpecError::ThesisTooShort);
    let untitled = VideoSpec::from_brief("   ", "t", "A long enough thesis for this video.", "p");
    assert!(matches!(untitled.unwrap_err(), SpecError::MissingTitle));
}

#[test]
fn text_with_yaml_syntax_in_it_is_stored_as_text() {
    let spec = VideoSpec::from_brief(
        "Title: with colon # and hash",
        "- a topic\n: with odd characters",
        "Thesis with \"quotes\", 'apostrophes' and {braces} that is long enough.",
        "p",
    )
    .unwrap();
    let again = VideoSpec::parse(&spec.to_markdown()).unwrap();
    assert_eq!(again.front.title, "Title: with colon # and hash");
    assert_eq!(
        again.front.topic.as_deref(),
        Some("- a topic\n: with odd characters")
    );
    assert_eq!(again.front.creator_thesis, spec.front.creator_thesis);
}
