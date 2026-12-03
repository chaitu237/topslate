use topslate_spec::{SpecError, VideoSpec};

const PROTO: &str = include_str!("fixtures/prototype.video.spec.md");

#[test]
fn parses_the_prototype_spec_unchanged() {
    let s = VideoSpec::parse(PROTO).unwrap();
    assert_eq!(s.front.rfc_id, "RFC-2026-042");
    assert_eq!(s.front.scenes.len(), 4);
    assert_eq!(s.front.scenes[1].duration_sec, 6.5);
    assert_eq!(s.front.render.fps, 24);
    assert!(s.front.extra.contains_key("model_radar_profile"));
    assert!(s.body.starts_with("# RFC-2026-042"));
}

#[test]
fn rewrite_round_trips_and_keeps_the_body_exactly() {
    let a = VideoSpec::parse(PROTO).unwrap();
    let b = VideoSpec::parse(&a.to_markdown()).unwrap();
    assert_eq!(a, b);
    assert_eq!(a.body, b.body);
    assert_eq!(a.brief_digest(), b.brief_digest());
    assert_eq!(a.script_digest(), b.script_digest());
    assert!(b.front.extra.contains_key("model_radar_profile"));
}

#[test]
fn windows_line_endings_parse() {
    assert!(VideoSpec::parse(&PROTO.replace('\n', "\r\n")).is_ok());
}

#[test]
fn rejects_bad_documents() {
    assert!(matches!(
        VideoSpec::parse("# no front matter"),
        Err(SpecError::MissingFrontmatter)
    ));
    assert!(matches!(
        VideoSpec::parse("---\ntitle: [unclosed\n---\n"),
        Err(SpecError::InvalidYaml(_))
    ));
    let short = PROTO.replace(
        "creator_thesis: \"Ceramic",
        "creator_thesis: \"x\"\nignored: \"Ceramic",
    );
    assert!(matches!(
        VideoSpec::parse(&short),
        Err(SpecError::ThesisTooShort)
    ));
    assert!(matches!(
        VideoSpec::parse(&PROTO.replace("fps: 24", "fps: 23")),
        Err(SpecError::UnsupportedFps(23))
    ));
    assert!(matches!(
        VideoSpec::parse(&PROTO.replace("duration_sec: 6.5", "duration_sec: 0.5")),
        Err(SpecError::BadDuration(_))
    ));
    assert!(matches!(
        VideoSpec::parse(&PROTO.replace("id: \"scene_02\"", "id: \"scene_01\"")),
        Err(SpecError::DuplicateSceneId(_))
    ));
    assert!(matches!(
        VideoSpec::parse(&PROTO.replace("cron: \"0 14 * * 1,4\"", "cron: \"soon\"")),
        Err(SpecError::BadCron(_))
    ));
}

#[test]
fn a_spec_with_no_scenes_or_platforms_is_rejected() {
    let cut = PROTO.find("scenes:").unwrap();
    let end = PROTO[cut..].find("\n---\n").unwrap() + cut;
    let no_scenes = format!("{}scenes: []{}", &PROTO[..cut], &PROTO[end..]);
    assert!(matches!(
        VideoSpec::parse(&no_scenes),
        Err(SpecError::NoScenes)
    ));
    let no_platforms = PROTO
        .replace("  - youtube\n  - instagram_reels\n  - x_video\n", "")
        .replace("target_platforms:", "target_platforms: []");
    assert!(matches!(
        VideoSpec::parse(&no_platforms),
        Err(SpecError::NoPlatforms)
    ));
}
