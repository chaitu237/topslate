//! Properties every sequence of edits must keep.

use proptest::prelude::*;
use topslate_core::testing::{fake_hash, seed_project};
use topslate_core::{
    Aspect, Clip, ClipId, Command, Flicks, Fps, MAX_SCENE_DURATION, MIN_SCENE_DURATION, Marker,
    MarkerCategory, MarkerId, Project, Scene, SceneId, Track, TrackId, TrackKind, apply,
};

/// A recipe for a command, turned into a real one against the project as it
/// stands when its turn comes.
#[derive(Debug, Clone)]
struct Op {
    kind: u8,
    pick: u64,
    amount_ms: i64,
    text: String,
}

fn arb_op() -> impl Strategy<Value = Op> {
    (0u8..19, any::<u64>(), -40_000i64..700_000, ".{0,40}").prop_map(
        |(kind, pick, amount_ms, text)| Op {
            kind,
            pick,
            amount_ms,
            text,
        },
    )
}

fn new_scene(id: String, ms: i64, text: &str) -> Scene {
    Scene {
        id: SceneId::new(id),
        title: text.to_string(),
        narration: text.to_string(),
        duration: Flicks::from_millis(ms),
        target_duration: Flicks::from_millis(ms),
        camera_rig: "ots_50mm".into(),
        style: "data_motion".into(),
        callout: None,
        picture: None,
        voice: None,
        j_cut_lead: Flicks::ZERO,
        footage: None,
    }
}

fn realise(op: &Op, p: &Project, counter: &mut u32) -> Command {
    let scenes = &p.sequence.scenes;
    let len = scenes.len().max(1);
    let pick = (op.pick % len as u64) as usize;
    let scene = scenes
        .get(pick)
        .map(|s| s.id.clone())
        .unwrap_or_else(|| SceneId::new("missing"));
    let mut fresh = || {
        *counter += 1;
        format!("gen_{counter}")
    };
    let amount = Flicks::from_millis(op.amount_ms);
    match op.kind {
        0 => {
            let span = p.sequence.total_duration().to_millis() + 2_000;
            Command::SplitScene {
                at: Flicks::from_millis((op.pick % span.max(1) as u64) as i64),
                left_id: SceneId::new(fresh()),
                right_id: SceneId::new(fresh()),
            }
        }
        1 => Command::TrimScene {
            scene,
            delta: amount,
        },
        2 => Command::RollEdit {
            left: scene,
            delta: amount,
        },
        3 => Command::MoveScene {
            scene,
            to_index: ((op.pick >> 8) % (len as u64 + 1)) as usize,
        },
        4 => Command::DeleteScene { scene },
        5 => {
            let remove = ((op.pick >> 4) % 3) as usize;
            let insert = (0..(op.pick >> 6) % 3)
                .map(|_| new_scene(fresh(), op.amount_ms.abs() % 9_000, &op.text))
                .collect();
            Command::SpliceScenes {
                index: pick,
                remove,
                insert,
            }
        }
        6 => Command::SetSceneDuration {
            scene,
            duration: amount,
        },
        7 => Command::SetNarration {
            scene,
            narration: op.text.clone(),
        },
        8 => Command::SetCamera {
            scene,
            camera_rig: op.text.clone(),
        },
        9 => Command::SetStyle {
            scene,
            style: op.text.clone(),
        },
        10 => Command::AddMarker {
            marker: Marker {
                id: MarkerId::new(fresh()),
                label: op.text.clone(),
                at: amount,
                category: MarkerCategory::Hook,
            },
        },
        11 => {
            let markers = &p.sequence.markers;
            let id = markers
                .get((op.pick % markers.len().max(1) as u64) as usize)
                .map(|m| m.id.clone())
                .unwrap_or_else(|| MarkerId::new("missing"));
            Command::RemoveMarker { marker: id }
        }
        12 => Command::SetScenePicture {
            scene,
            picture: (!op.pick.is_multiple_of(4)).then(|| fake_hash((op.pick % 10) as u8)),
        },
        13 => Command::SetSceneVoice {
            scene,
            voice: (!op.pick.is_multiple_of(4)).then(|| fake_hash((op.pick % 10) as u8)),
        },
        14 => Command::AddTrack {
            index: (op.pick % (p.sequence.tracks.len() as u64 + 2)) as usize,
            track: Track {
                id: TrackId::new(fresh()),
                kind: TrackKind::Audio,
                clips: vec![],
            },
        },
        15 => Command::RemoveTrack {
            track: pick_track(p, op.pick),
        },
        16 => Command::AddClip {
            track: pick_track(p, op.pick),
            clip: Clip {
                id: ClipId::new(fresh()),
                asset: fake_hash((op.pick % 10) as u8),
                start: Flicks::from_millis(op.amount_ms.abs()),
                duration: Flicks::from_millis(1_000 + (op.pick % 5_000) as i64),
                source_in: Flicks::ZERO,
                gain_millibel: -((op.pick % 2_000) as i32),
                fade_in: Flicks::from_millis((op.pick % 500) as i64),
                fade_out: Flicks::ZERO,
            },
        },
        17 => {
            let track = pick_track(p, op.pick);
            let clip = p
                .sequence
                .tracks
                .iter()
                .find(|t| t.id == track)
                .and_then(|t| t.clips.get((op.pick >> 8) as usize % t.clips.len().max(1)))
                .map(|c| c.id.clone())
                .unwrap_or_else(|| ClipId::new("missing"));
            Command::RemoveClip { track, clip }
        }
        _ => {
            let mut kept: Vec<Scene> = scenes.iter().rev().take(pick + 1).cloned().collect();
            if let Some(first) = kept.first_mut() {
                first.narration = op.text.clone();
            }
            Command::ReplaceScript {
                title: op.text.clone(),
                fps: if op.pick.is_multiple_of(2) {
                    Fps::F30
                } else {
                    Fps::F24
                },
                aspect: if op.pick.is_multiple_of(3) {
                    Aspect::Vertical
                } else {
                    Aspect::Landscape
                },
                scenes: kept,
            }
        }
    }
}

fn pick_track(p: &Project, pick: u64) -> TrackId {
    let tracks = &p.sequence.tracks;
    tracks
        .get((pick % tracks.len().max(1) as u64) as usize)
        .map(|t| t.id.clone())
        .unwrap_or_else(|| TrackId::new("missing"))
}

fn assert_invariants(p: &Project) {
    let scenes = &p.sequence.scenes;
    assert!(!scenes.is_empty(), "sequence became empty");
    let mut ids: Vec<&str> = scenes.iter().map(|s| s.id.as_str()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), scenes.len(), "duplicate scene ids");
    for s in scenes {
        assert!(
            s.duration >= MIN_SCENE_DURATION && s.duration <= MAX_SCENE_DURATION,
            "scene {} lasts {} ms",
            s.id,
            s.duration.to_millis()
        );
    }
    let keys: Vec<_> = p
        .sequence
        .markers
        .iter()
        .map(|m| (m.at, m.id.clone()))
        .collect();
    let mut sorted = keys.clone();
    sorted.sort();
    assert_eq!(keys, sorted, "markers out of order");

    let mut track_ids: Vec<&str> = p.sequence.tracks.iter().map(|t| t.id.as_str()).collect();
    track_ids.sort_unstable();
    track_ids.dedup();
    assert_eq!(
        track_ids.len(),
        p.sequence.tracks.len(),
        "duplicate track ids"
    );
    for track in &p.sequence.tracks {
        let keys: Vec<_> = track
            .clips
            .iter()
            .map(|c| (c.start, c.id.clone()))
            .collect();
        let mut sorted = keys.clone();
        sorted.sort();
        assert_eq!(keys, sorted, "clips out of order on {}", track.id);
        sorted.dedup_by(|a, b| a.1 == b.1);
        assert_eq!(sorted.len(), track.clips.len(), "duplicate clip ids");
    }
}

proptest! {
    #[test]
    fn an_edit_followed_by_its_inverse_changes_nothing(ops in prop::collection::vec(arb_op(), 1..40)) {
        let mut p = seed_project();
        let mut counter = 0;
        for op in &ops {
            let cmd = realise(op, &p, &mut counter);
            if let Ok(applied) = apply(&p, &cmd) {
                let back = apply(&applied.project, &applied.inverse)
                    .unwrap_or_else(|e| panic!("inverse of {cmd:?} failed: {e}"));
                prop_assert_eq!(&back.project, &p, "inverse of {:?} did not restore", cmd);
                p = applied.project;
            }
        }
    }

    #[test]
    fn every_successful_edit_keeps_the_timeline_valid(ops in prop::collection::vec(arb_op(), 1..40)) {
        let mut p = seed_project();
        let mut counter = 0;
        for op in &ops {
            if let Ok(applied) = apply(&p, &realise(op, &p, &mut counter)) {
                assert_invariants(&applied.project);
                p = applied.project;
            }
        }
    }

    #[test]
    fn edits_never_panic_on_arbitrary_narration(
        texts in prop::collection::vec(any::<String>(), 4),
        ops in prop::collection::vec(arb_op(), 1..40),
    ) {
        let mut p = seed_project();
        for (scene, text) in p.sequence.scenes.iter_mut().zip(texts) {
            scene.narration = text;
        }
        let mut counter = 0;
        for op in &ops {
            if let Ok(applied) = apply(&p, &realise(op, &p, &mut counter)) {
                p = applied.project;
            }
        }
    }

    #[test]
    fn only_script_edits_report_touching_the_script(ops in prop::collection::vec(arb_op(), 1..40)) {
        let mut p = seed_project();
        let mut counter = 0;
        for op in &ops {
            let cmd = realise(op, &p, &mut counter);
            if let Ok(applied) = apply(&p, &cmd) {
                let fine = matches!(
                    cmd,
                    Command::TrimScene { .. }
                        | Command::RollEdit { .. }
                        | Command::SetSceneDuration { .. }
                        | Command::AddMarker { .. }
                        | Command::RemoveMarker { .. }
                        | Command::RestoreMarker { .. }
                        | Command::SetScenePicture { .. }
                        | Command::SetSceneVoice { .. }
                        | Command::AddTrack { .. }
                        | Command::RemoveTrack { .. }
                        | Command::AddClip { .. }
                        | Command::RemoveClip { .. }
                );
                prop_assert_eq!(applied.touches_script, !fine, "{:?}", cmd);
                p = applied.project;
            }
        }
    }
}
