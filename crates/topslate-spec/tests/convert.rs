use topslate_core::{Aspect, Command, Flicks, SceneId, apply};
use topslate_spec::{VideoSpec, no_files};

const PROTO: &str = include_str!("fixtures/prototype.video.spec.md");

#[test]
fn new_project_matches_the_seed() {
    let p = VideoSpec::parse(PROTO)
        .unwrap()
        .new_project(&no_files)
        .unwrap();
    assert_eq!(p, topslate_core::testing::seed_project());
}

#[test]
fn replace_script_keeps_timeline_durations_and_assets_for_known_scenes() {
    let spec = VideoSpec::parse(PROTO).unwrap();
    let mut p = spec.new_project(&no_files).unwrap();
    p = apply(
        &p,
        &Command::TrimScene {
            scene: SceneId::new("scene_01"),
            delta: Flicks::from_millis(700),
        },
    )
    .unwrap()
    .project;
    let mut edited = spec.clone();
    edited.front.scenes[0].narration = "New line.".into();
    edited.front.scenes.remove(3);
    let out = apply(&p, &edited.to_replace_script(&p, &no_files).unwrap()).unwrap();
    assert_eq!(out.project.sequence.scenes.len(), 3);
    assert_eq!(out.project.sequence.scenes[0].narration, "New line.");
    assert_eq!(
        out.project.sequence.scenes[0].duration,
        Flicks::from_millis(6_700)
    );
    assert_eq!(
        out.project.sequence.scenes[0].target_duration,
        Flicks::from_millis(6_000)
    );
    assert!(out.touches_script);
}

#[test]
fn a_scene_new_to_the_project_starts_at_its_target_length() {
    let spec = VideoSpec::parse(PROTO).unwrap();
    let p = spec.new_project(&no_files).unwrap();
    let mut edited = spec.clone();
    let mut extra = edited.front.scenes[0].clone();
    extra.id = "scene_05".into();
    extra.duration_sec = 3.25;
    edited.front.scenes.push(extra);
    edited.front.render.primary_aspect_ratio = "9:16".into();
    let out = apply(&p, &edited.to_replace_script(&p, &no_files).unwrap())
        .unwrap()
        .project;
    assert_eq!(out.sequence.scenes[4].duration, Flicks::from_millis(3_250));
    assert_eq!(
        out.sequence.scenes[4].target_duration,
        Flicks::from_millis(3_250)
    );
    assert_eq!(out.aspect, Aspect::Vertical);
}

#[test]
fn fine_edits_leave_the_script_digest_alone_and_script_edits_change_it() {
    let mut spec = VideoSpec::parse(PROTO).unwrap();
    let before = spec.script_digest();
    let p = spec.new_project(&no_files).unwrap();
    let trimmed = apply(
        &p,
        &Command::TrimScene {
            scene: SceneId::new("scene_01"),
            delta: Flicks::from_millis(700),
        },
    )
    .unwrap()
    .project;
    spec.update_from_project(&trimmed);
    assert_eq!(spec.script_digest(), before);
    let moved = apply(
        &trimmed,
        &Command::MoveScene {
            scene: SceneId::new("scene_01"),
            to_index: 2,
        },
    )
    .unwrap()
    .project;
    spec.update_from_project(&moved);
    assert_ne!(spec.script_digest(), before);
    assert_eq!(spec.front.scenes[2].id, "scene_01");
}

#[test]
fn updating_from_a_project_keeps_approval_fields_and_unknown_keys() {
    let mut spec = VideoSpec::parse(PROTO).unwrap();
    spec.approve("producer@example.com", "2026-11-12T10:00:00Z");
    let p = spec.new_project(&no_files).unwrap();
    spec.update_from_project(&p);
    assert!(spec.is_approved());
    assert!(spec.front.extra.contains_key("model_radar_profile"));
    assert_eq!(
        spec.front.render.secondary_aspect_ratio.as_deref(),
        Some("9:16")
    );
}
