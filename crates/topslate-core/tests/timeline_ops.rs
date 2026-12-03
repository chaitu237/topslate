//! The prototype's timeline behaviour, ported.

use topslate_core::testing::{fake_hash, seed_project, seed_project_with_media};
use topslate_core::{
    Clip, ClipId, Command, EditError, Flicks, MAX_SCENE_DURATION, MIN_SCENE_DURATION, Marker,
    MarkerCategory, MarkerId, ProblemKind, SceneId, Severity, Track, TrackId, TrackKind, apply,
    validate,
};

fn ms(n: i64) -> Flicks {
    Flicks::from_millis(n)
}

fn sid(s: &str) -> SceneId {
    SceneId::new(s)
}

#[test]
fn split_trim_move_delete_keep_the_timeline_contiguous() {
    let p0 = seed_project();
    let total0 = p0.sequence.total_duration();
    let split = apply(
        &p0,
        &Command::SplitScene {
            at: ms(2_600),
            left_id: sid("s1a"),
            right_id: sid("s1b"),
        },
    )
    .unwrap();
    assert_eq!(split.project.sequence.scenes.len(), 5);
    assert_eq!(split.project.sequence.total_duration(), total0);
    assert_eq!(split.project.sequence.scenes[0].duration, ms(2_600));
    assert_eq!(split.project.sequence.scenes[1].duration, ms(3_400));
    assert!(
        split.project.sequence.scenes[0]
            .title
            .ends_with(" (Part 1)")
    );
    assert!(split.touches_script);

    let trimmed = apply(
        &split.project,
        &Command::TrimScene {
            scene: sid("s1a"),
            delta: ms(1_000),
        },
    )
    .unwrap();
    assert_eq!(
        trimmed.project.sequence.total_duration(),
        total0 + ms(1_000)
    );
    assert!(!trimmed.touches_script);

    let moved = apply(
        &trimmed.project,
        &Command::MoveScene {
            scene: sid("s1a"),
            to_index: 1,
        },
    )
    .unwrap();
    assert_eq!(moved.project.sequence.scenes[1].id, sid("s1a"));

    let first = moved.project.sequence.scenes[0].id.clone();
    let deleted = apply(&moved.project, &Command::DeleteScene { scene: first }).unwrap();
    assert_eq!(deleted.project.sequence.scenes.len(), 4);
}

#[test]
fn split_refuses_within_1_2_seconds_of_an_edge() {
    let p = seed_project();
    let cmd = |at| Command::SplitScene {
        at,
        left_id: sid("a"),
        right_id: sid("b"),
    };
    assert_eq!(
        apply(&p, &cmd(ms(1_199))).unwrap_err(),
        EditError::SplitTooCloseToEdge
    );
    assert_eq!(
        apply(&p, &cmd(ms(4_801))).unwrap_err(),
        EditError::SplitTooCloseToEdge
    );
    assert!(apply(&p, &cmd(ms(1_200))).is_ok());
}

#[test]
fn split_handles_awkward_narration() {
    for text in ["", "word", "बैटरीक्षमता", "🚀🚀🚀"] {
        let mut p = seed_project();
        p.sequence.scenes[0].narration = text.to_string();
        let out = apply(
            &p,
            &Command::SplitScene {
                at: ms(3_000),
                left_id: sid("a"),
                right_id: sid("b"),
            },
        )
        .unwrap();
        assert_eq!(out.project.sequence.scenes[0].narration, text);
        assert_eq!(
            out.project.sequence.scenes[1].narration,
            format!("{text} (cont.)")
        );
    }
}

#[test]
fn roll_edit_keeps_total_and_clamps() {
    let p = seed_project();
    let total = p.sequence.total_duration();
    let r = apply(
        &p,
        &Command::RollEdit {
            left: sid("scene_01"),
            delta: ms(400),
        },
    )
    .unwrap();
    assert_eq!(r.project.sequence.total_duration(), total);
    assert_eq!(r.project.sequence.scenes[0].duration, ms(6_400));
    assert_eq!(r.project.sequence.scenes[1].duration, ms(6_100));
    let big = apply(
        &p,
        &Command::RollEdit {
            left: sid("scene_01"),
            delta: ms(60_000),
        },
    )
    .unwrap();
    assert_eq!(big.project.sequence.scenes[1].duration, MIN_SCENE_DURATION);
    assert_eq!(
        apply(
            &p,
            &Command::RollEdit {
                left: sid("scene_04"),
                delta: ms(400)
            }
        )
        .unwrap_err(),
        EditError::NoFollowingScene
    );
}

#[test]
fn trim_clamps_to_min_and_max() {
    let p = seed_project();
    let short = apply(
        &p,
        &Command::TrimScene {
            scene: sid("scene_01"),
            delta: ms(-60_000),
        },
    )
    .unwrap();
    assert_eq!(
        short.project.sequence.scenes[0].duration,
        MIN_SCENE_DURATION
    );
    let long = apply(
        &p,
        &Command::TrimScene {
            scene: sid("scene_01"),
            delta: ms(10_000_000),
        },
    )
    .unwrap();
    assert_eq!(long.project.sequence.scenes[0].duration, MAX_SCENE_DURATION);
    assert_eq!(
        apply(
            &short.project,
            &Command::TrimScene {
                scene: sid("scene_01"),
                delta: ms(-1)
            }
        )
        .unwrap_err(),
        EditError::NoChange
    );
}

#[test]
fn cannot_delete_the_only_scene() {
    let mut p = seed_project();
    p.sequence.scenes.truncate(1);
    assert_eq!(
        apply(
            &p,
            &Command::DeleteScene {
                scene: sid("scene_01")
            }
        )
        .unwrap_err(),
        EditError::LastScene
    );
}

#[test]
fn markers_stay_sorted_and_clamped() {
    let p = seed_project();
    let mk = |id: &str, at, label: &str| Command::AddMarker {
        marker: Marker {
            id: MarkerId::new(id),
            label: label.into(),
            at,
            category: MarkerCategory::Chapter,
        },
    };
    let a = apply(&p, &mk("m1", ms(8_000), "Midpoint")).unwrap().project;
    let b = apply(&a, &mk("m2", ms(1_500), "Hook")).unwrap().project;
    assert_eq!(
        b.sequence
            .markers
            .iter()
            .map(|m| m.label.as_str())
            .collect::<Vec<_>>(),
        ["Hook", "Midpoint"]
    );
    let c = apply(&b, &mk("m3", ms(999_000), "End")).unwrap().project;
    assert_eq!(c.sequence.markers[2].at, c.sequence.total_duration());
    assert_eq!(
        apply(&c, &mk("m1", ms(0), "dup")).unwrap_err(),
        EditError::DuplicateId("m1".into())
    );
}

#[test]
fn command_json_is_tagged() {
    let json = serde_json::to_string(&Command::TrimScene {
        scene: sid("s"),
        delta: ms(1),
    })
    .unwrap();
    assert!(json.starts_with("{\"type\":\"trim_scene\""));
}

#[test]
fn roll_edit_never_pushes_a_scene_past_the_maximum() {
    let p = seed_project();
    let near_max = Command::SetSceneDuration {
        scene: sid("scene_01"),
        duration: MAX_SCENE_DURATION - ms(100),
    };
    let p = apply(&p, &near_max).unwrap().project;
    let rolled = apply(
        &p,
        &Command::RollEdit {
            left: sid("scene_01"),
            delta: ms(4_000),
        },
    )
    .unwrap();
    assert_eq!(
        rolled.project.sequence.scenes[0].duration,
        MAX_SCENE_DURATION
    );
    assert_eq!(rolled.project.sequence.scenes[1].duration, ms(6_400));
    assert_eq!(
        rolled.inverse,
        Command::RollEdit {
            left: sid("scene_01"),
            delta: ms(-100)
        }
    );
}

fn clip(id: &str, start_ms: i64) -> Clip {
    Clip {
        id: ClipId::new(id),
        asset: fake_hash(9),
        start: ms(start_ms),
        duration: ms(2_000),
        source_in: Flicks::ZERO,
        gain_millibel: 0,
        fade_in: Flicks::ZERO,
        fade_out: Flicks::ZERO,
    }
}

fn track(id: &str) -> Track {
    Track {
        id: TrackId::new(id),
        kind: TrackKind::Audio,
        clips: vec![],
    }
}

#[test]
fn picture_and_voice_are_set_and_undone() {
    let p0 = seed_project();
    let set = Command::SetScenePicture {
        scene: sid("scene_02"),
        picture: Some(fake_hash(1)),
    };
    let a = apply(&p0, &set).unwrap();
    assert_eq!(a.project.sequence.scenes[1].picture, Some(fake_hash(1)));
    assert!(!a.touches_script);
    assert_eq!(apply(&a.project, &set).unwrap_err(), EditError::NoChange);
    assert_eq!(apply(&a.project, &a.inverse).unwrap().project, p0);

    let voice = Command::SetSceneVoice {
        scene: sid("scene_02"),
        voice: Some(fake_hash(2)),
    };
    let b = apply(&a.project, &voice).unwrap();
    assert_eq!(b.project.sequence.scenes[1].voice, Some(fake_hash(2)));
    assert!(!b.touches_script);
    assert_eq!(apply(&b.project, &b.inverse).unwrap().project, a.project);

    let missing = Command::SetSceneVoice {
        scene: sid("nope"),
        voice: None,
    };
    assert_eq!(
        apply(&p0, &missing).unwrap_err(),
        EditError::SceneNotFound(sid("nope"))
    );
}

#[test]
fn tracks_and_clips_are_added_and_removed() {
    let p0 = seed_project();
    let add = Command::AddTrack {
        index: 0,
        track: track("music"),
    };
    let a = apply(&p0, &add).unwrap();
    assert!(!a.touches_script);
    assert_eq!(a.project.sequence.tracks.len(), 1);
    assert_eq!(
        apply(&a.project, &add).unwrap_err(),
        EditError::DuplicateId("music".into())
    );
    let too_far = Command::AddTrack {
        index: 5,
        track: track("other"),
    };
    assert_eq!(
        apply(&a.project, &too_far).unwrap_err(),
        EditError::IndexOutOfRange
    );

    // Clips stay ordered by start whatever order they arrive in.
    let late = Command::AddClip {
        track: TrackId::new("music"),
        clip: clip("c2", 4_000),
    };
    let early = Command::AddClip {
        track: TrackId::new("music"),
        clip: clip("c1", 0),
    };
    let b = apply(&a.project, &late).unwrap();
    let c = apply(&b.project, &early).unwrap();
    let order: Vec<&str> = c.project.sequence.tracks[0]
        .clips
        .iter()
        .map(|k| k.id.as_str())
        .collect();
    assert_eq!(order, ["c1", "c2"]);
    assert_eq!(
        apply(&c.project, &early).unwrap_err(),
        EditError::DuplicateId("c1".into())
    );
    assert_eq!(apply(&c.project, &c.inverse).unwrap().project, b.project);

    let remove_clip = Command::RemoveClip {
        track: TrackId::new("music"),
        clip: ClipId::new("c2"),
    };
    let d = apply(&c.project, &remove_clip).unwrap();
    assert_eq!(d.project.sequence.tracks[0].clips.len(), 1);
    assert_eq!(apply(&d.project, &d.inverse).unwrap().project, c.project);

    // Removing a track takes its clips with it, and undo brings them all back.
    let remove_track = Command::RemoveTrack {
        track: TrackId::new("music"),
    };
    let e = apply(&c.project, &remove_track).unwrap();
    assert!(e.project.sequence.tracks.is_empty());
    assert_eq!(apply(&e.project, &e.inverse).unwrap().project, c.project);

    assert_eq!(
        apply(&p0, &remove_track).unwrap_err(),
        EditError::TrackNotFound(TrackId::new("music"))
    );
    assert_eq!(
        apply(
            &a.project,
            &Command::RemoveClip {
                track: TrackId::new("music"),
                clip: ClipId::new("ghost"),
            }
        )
        .unwrap_err(),
        EditError::ClipNotFound(ClipId::new("ghost"))
    );
    assert_eq!(
        apply(&p0, &late).unwrap_err(),
        EditError::TrackNotFound(TrackId::new("music"))
    );
}

#[test]
fn a_scene_without_a_picture_blocks_and_one_without_narration_needs_no_voice() {
    let blocking = |p: &topslate_core::Project| -> Vec<(ProblemKind, String)> {
        validate(p)
            .into_iter()
            .filter(|x| x.severity == Severity::Blocking)
            .map(|x| (x.kind, x.scene.map(|s| s.to_string()).unwrap_or_default()))
            .collect()
    };
    let ready = seed_project_with_media();
    assert_eq!(blocking(&ready), vec![]);

    let mut p = ready.clone();
    p.sequence.scenes[0].picture = None;
    p.sequence.scenes[1].voice = None;
    assert_eq!(
        blocking(&p),
        vec![
            (ProblemKind::MissingPicture, "scene_01".to_string()),
            (ProblemKind::MissingVoice, "scene_02".to_string()),
        ]
    );

    let mut silent = ready.clone();
    silent.sequence.scenes[2].narration = "   ".into();
    silent.sequence.scenes[2].voice = None;
    assert_eq!(blocking(&silent), vec![]);
}

#[test]
fn old_clips_without_levels_still_load() {
    let json = format!(
        r#"{{"id":"c","asset":"{}","start":0,"duration":705600000,"source_in":0}}"#,
        fake_hash(3)
    );
    let clip: Clip = serde_json::from_str(&json).unwrap();
    assert_eq!(clip.gain_millibel, 0);
    assert_eq!(clip.fade_in, Flicks::ZERO);
    assert_eq!(clip.fade_out, Flicks::ZERO);
}
