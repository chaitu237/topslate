//! D4: every edit on a scene that is a clip of footage can be undone exactly,
//! and none can reach outside the video the clip comes from.

use proptest::prelude::*;
use topslate_core::testing::{fake_hash, seed_project};
use topslate_core::{Command, EditError, Flicks, Footage, Project, SceneId, apply};

const FILE_MS: i64 = 120_000;

fn ms(value: i64) -> Flicks {
    Flicks::from_millis(value)
}

/// The seed project with its second and third scenes made clips of a
/// two-minute video, starting 10 s and 40 s into it.
fn project() -> Project {
    let mut p = seed_project();
    for (index, start) in [(1, 10_000), (2, 40_000)] {
        let scene = &mut p.sequence.scenes[index];
        scene.picture = None;
        scene.voice = None;
        scene.target_duration = scene.duration;
        scene.footage = Some(Footage {
            file: "talk.mp4".to_string(),
            asset: fake_hash(7),
            source_in: ms(start),
            source_length: ms(FILE_MS),
            reframe: Vec::new(),
        });
    }
    p
}

fn id(p: &Project, index: usize) -> SceneId {
    p.sequence.scenes[index].id.clone()
}

fn bytes(p: &Project) -> String {
    serde_json::to_string(p).unwrap()
}

fn assert_inside_the_file(p: &Project) {
    for scene in &p.sequence.scenes {
        let Some(footage) = &scene.footage else {
            continue;
        };
        assert!(
            footage.source_in >= Flicks::ZERO,
            "{} starts before the file",
            scene.id
        );
        assert!(
            footage.source_in + scene.duration <= footage.source_length,
            "{} runs past the end of the file",
            scene.id
        );
        assert_eq!(scene.target_duration, scene.duration, "{}", scene.id);
    }
}

#[derive(Debug, Clone)]
struct Op {
    kind: u8,
    pick: u64,
    amount_ms: i64,
}

fn realise(op: &Op, p: &Project, counter: &mut u32) -> Command {
    let scenes = &p.sequence.scenes;
    let scene = scenes[(op.pick % scenes.len() as u64) as usize].id.clone();
    let delta = ms(op.amount_ms);
    let mut fresh = || {
        *counter += 1;
        SceneId::new(format!("cut_{counter}"))
    };
    match op.kind {
        0 => Command::SplitScene {
            at: ms((op.pick % (p.sequence.total_duration().to_millis() as u64 + 1)) as i64),
            left_id: fresh(),
            right_id: fresh(),
        },
        1 => Command::TrimScene { scene, delta },
        2 => Command::TrimSceneHead { scene, delta },
        3 => Command::RollEdit { left: scene, delta },
        4 => Command::SlipScene { scene, delta },
        5 => Command::DeleteScene { scene },
        _ => Command::MoveScene {
            scene,
            to_index: ((op.pick >> 8) % scenes.len() as u64) as usize,
        },
    }
}

proptest! {
    #[test]
    fn every_edit_on_footage_is_undone_byte_for_byte_and_stays_inside_the_file(
        ops in prop::collection::vec(
            (0u8..7, any::<u64>(), -30_000i64..30_000)
                .prop_map(|(kind, pick, amount_ms)| Op { kind, pick, amount_ms }),
            1..40,
        )
    ) {
        let mut p = project();
        let mut counter = 0;
        for op in &ops {
            let command = realise(op, &p, &mut counter);
            if let Ok(applied) = apply(&p, &command) {
                assert_inside_the_file(&applied.project);
                let back = apply(&applied.project, &applied.inverse)
                    .unwrap_or_else(|e| panic!("the inverse of {command:?} failed: {e}"));
                prop_assert_eq!(bytes(&back.project), bytes(&p), "undoing {:?}", command);
                p = applied.project;
            }
        }
    }
}

#[test]
fn slip_moves_the_in_point_and_keeps_the_length() {
    let p = project();
    let slipped = apply(
        &p,
        &Command::SlipScene {
            scene: id(&p, 1),
            delta: ms(2_500),
        },
    )
    .unwrap();
    let (before, after) = (&p.sequence.scenes[1], &slipped.project.sequence.scenes[1]);
    assert_eq!(after.footage.as_ref().unwrap().source_in, ms(12_500));
    assert_eq!(after.duration, before.duration);
    assert!(slipped.touches_script, "the spec file records the in point");
}

#[test]
fn slip_past_the_files_start_or_end_is_refused_and_a_made_scene_cannot_slip() {
    let p = project();
    let slip = |index: usize, by: i64| {
        apply(
            &p,
            &Command::SlipScene {
                scene: id(&p, index),
                delta: ms(by),
            },
        )
        .map(|_| ())
    };
    assert_eq!(slip(1, -10_001), Err(EditError::OutsideFootage));
    assert!(slip(1, -10_000).is_ok(), "exactly to the start is allowed");
    let room = FILE_MS - 10_000 - p.sequence.scenes[1].duration.to_millis();
    assert!(slip(1, room).is_ok(), "exactly to the end is allowed");
    assert_eq!(slip(1, room + 1), Err(EditError::OutsideFootage));
    assert_eq!(slip(0, 1_000), Err(EditError::NotFootage));
    assert_eq!(slip(1, 0), Err(EditError::NoChange));
}

#[test]
fn splitting_a_clip_gives_the_right_half_the_matching_in_point() {
    let p = project();
    let start = p.sequence.scene_start(1);
    let length = p.sequence.scenes[1].duration;
    let cut = apply(
        &p,
        &Command::SplitScene {
            at: start + ms(2_000),
            left_id: SceneId::new("left"),
            right_id: SceneId::new("right"),
        },
    )
    .unwrap()
    .project;
    let (left, right) = (&cut.sequence.scenes[1], &cut.sequence.scenes[2]);
    assert_eq!(left.footage.as_ref().unwrap().source_in, ms(10_000));
    assert_eq!(left.duration, ms(2_000));
    assert_eq!(right.footage.as_ref().unwrap().source_in, ms(12_000));
    assert_eq!(right.duration, length - ms(2_000));
    assert_inside_the_file(&cut);
}

#[test]
fn trimming_the_head_moves_the_in_point_and_the_tail_cannot_pass_the_end() {
    let p = project();
    let length = p.sequence.scenes[1].duration;
    let head = apply(
        &p,
        &Command::TrimSceneHead {
            scene: id(&p, 1),
            delta: ms(1_000),
        },
    )
    .unwrap()
    .project;
    assert_eq!(
        head.sequence.scenes[1].footage.as_ref().unwrap().source_in,
        ms(11_000)
    );
    assert_eq!(head.sequence.scenes[1].duration, length - ms(1_000));
    // Earlier than the start of the file.
    assert_eq!(
        apply(
            &p,
            &Command::TrimSceneHead {
                scene: id(&p, 1),
                delta: ms(-10_001)
            }
        )
        .map(|_| ()),
        Err(EditError::OutsideFootage)
    );

    // A clip ending 1 s before the end of its file can grow by 1 s and no more.
    let mut near_end = project();
    let footage = near_end.sequence.scenes[1].footage.as_mut().unwrap();
    footage.source_in = ms(FILE_MS - 1_000) - length;
    let grow = |by: i64| {
        apply(
            &near_end,
            &Command::TrimScene {
                scene: id(&near_end, 1),
                delta: ms(by),
            },
        )
        .map(|_| ())
    };
    assert!(grow(1_000).is_ok());
    assert_eq!(grow(1_001), Err(EditError::OutsideFootage));
}

#[test]
fn rolling_a_cut_next_to_a_clip_moves_its_in_point_with_the_cut() {
    let p = project();
    // The cut between the made first scene and the clip after it moves 1 s later.
    let rolled = apply(
        &p,
        &Command::RollEdit {
            left: id(&p, 0),
            delta: ms(1_000),
        },
    )
    .unwrap();
    let clip = &rolled.project.sequence.scenes[1];
    assert_eq!(clip.footage.as_ref().unwrap().source_in, ms(11_000));
    assert_eq!(clip.duration, p.sequence.scenes[1].duration - ms(1_000));
    assert_eq!(
        rolled.project.sequence.total_duration(),
        p.sequence.total_duration()
    );
    assert!(rolled.touches_script);
}
