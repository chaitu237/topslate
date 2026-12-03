//! Pictures and camera moves.

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use common::*;
use topslate_core::testing::fake_hash;
use topslate_core::{Flicks, Fps};
use topslate_media::Picture;
use topslate_render::{
    Compositor, FrameSize, PictureCache, PictureSource, RenderError, RenderInputs,
};

#[test]
fn push_in_starts_wide_and_ends_tight() {
    let (project, pictures) = project_with(marked_picture(1600, 900));
    // The fourth scene uses the push-in move.
    let start = project.sequence.scene_start(3);
    let last = start + project.sequence.scenes[3].duration - Flicks::from_frames(1, Fps::F24);
    let target = landscape(480, 270);

    let first_frame = render(&project, &pictures, start, &target);
    let last_frame = render(&project, &pictures, last, &target);
    assert_matches_reference("push_in_first", &first_frame);
    assert_matches_reference("push_in_last", &last_frame);

    // At scale 1.0 the square is a fifth of the frame height: 54 by 54.
    let (wide, tight) = (count(&first_frame, RED, 40), count(&last_frame, RED, 40));
    assert!((2_600..=3_200).contains(&wide), "{wide}");
    assert!(tight as f64 > wide as f64 * 1.4, "{wide} then {tight}");
    let (x, y) = centre_of(&last_frame, RED, 40);
    assert!(
        (x - 239.5).abs() < 1.5 && (y - 134.5).abs() < 1.5,
        "({x}, {y})"
    );
}

#[test]
fn a_move_eases_in_and_out() {
    let (project, pictures) = project_with(marked_picture(1600, 900));
    let start = project.sequence.scene_start(3);
    let length = project.sequence.scenes[3].duration;
    let target = landscape(480, 270);
    let red_at = |permille: i64| {
        let at = start + Flicks(length.0 * permille / 1000);
        count(&render(&project, &pictures, at, &target), RED, 40) as f64
    };
    let (a, b, c, d, e) = (
        red_at(0),
        red_at(100),
        red_at(500),
        red_at(900),
        red_at(999),
    );
    // The first and last tenth move so little that the square may not gain a
    // whole pixel; it must never shrink.
    assert!(a <= b && b < c && c < d && d <= e, "{a} {b} {c} {d} {e}");
    // Slow at both ends, fast in the middle.
    assert!(b - a < (c - b) / 2.0, "start is gentle: {a} {b} {c}");
    assert!(e - d < (d - c) / 2.0, "end is gentle: {c} {d} {e}");
}

#[test]
fn a_portrait_picture_fills_a_landscape_frame_and_the_reverse() {
    for (picture, target) in [
        (marked_picture(900, 1600), landscape(480, 270)),
        (marked_picture(1600, 900), vertical(270, 480)),
        (marked_picture(300, 300), landscape(480, 270)),
    ] {
        let (project, pictures) = project_with(picture);
        for scene in 0..4 {
            let frame = render(
                &project,
                &pictures,
                project.sequence.scene_start(scene),
                &target,
            );
            assert_eq!(
                count(&frame, SLATE, 2),
                0,
                "scene {scene} leaves the frame uncovered"
            );
        }
    }
}

#[test]
fn a_picture_with_odd_dimensions_renders() {
    let (project, pictures) = project_with(marked_picture(641, 359));
    let frame = render(&project, &pictures, Flicks::ZERO, &landscape(480, 270));
    assert_eq!(frame.rgba.len(), 480 * 270 * 4);
    assert_eq!(count(&frame, SLATE, 2), 0);
}

#[test]
fn the_vertical_target_is_cropped_around_the_centre() {
    let (project, pictures) = project_with(marked_picture(1600, 900));
    // The second scene's move stays centred.
    let at = project.sequence.scene_start(1) + Flicks::from_millis(2_000);
    let frame = render(&project, &pictures, at, &vertical(1080, 1920));
    assert_eq!((frame.size.width, frame.size.height), (1080, 1920));
    let (x, y) = centre_of(&frame, RED, 40);
    assert!(
        (x - 539.5).abs() < 2.0 && (y - 959.5).abs() < 2.0,
        "({x}, {y})"
    );
    assert_eq!(count(&frame, SLATE, 2), 0);
}

#[test]
fn a_scene_without_a_picture_shows_the_slate() {
    let (mut project, pictures) = project_with(marked_picture(320, 180));
    project.sequence.scenes[0].picture = None;
    let frame = render(&project, &pictures, Flicks::ZERO, &landscape(160, 90));
    assert_eq!(count(&frame, SLATE, 0), 160 * 90);
    assert!(frame.rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
}

#[test]
fn the_same_inputs_give_the_same_bytes() {
    let (project, pictures) = project_with(marked_picture(1600, 900));
    let at = Flicks::from_millis(7_777);
    let target = landscape(480, 270);
    assert_eq!(
        render(&project, &pictures, at, &target).rgba,
        render(&project, &pictures, at, &target).rgba
    );
}

#[test]
fn an_unknown_camera_name_uses_the_default_move() {
    let (mut project, pictures) = project_with(marked_picture(1600, 900));
    let at = Flicks::from_millis(3_000);
    let target = landscape(480, 270);
    project.sequence.scenes[0].camera_rig = "default".into();
    let with_default = render(&project, &pictures, at, &target);
    project.sequence.scenes[0].camera_rig = "crane_over_the_moon".into();
    let with_unknown = render(&project, &pictures, at, &target);
    assert_eq!(with_default.rgba, with_unknown.rgba);
}

#[test]
fn time_outside_the_video_is_an_error_not_a_panic() {
    let (project, pictures) = project_with(marked_picture(320, 180));
    let inputs = RenderInputs {
        project: &project,
        cues: &Default::default(),
        pictures: &pictures,
        footage: &topslate_render::NoFootage,
    };
    let compositor = compositor();
    let target = landscape(160, 90);
    let total = project.sequence.total_duration();
    for at in [
        total,
        total + Flicks::from_millis(1),
        Flicks(-1),
        Flicks(i64::MAX),
    ] {
        assert!(matches!(
            compositor.frame(&inputs, at, &target),
            Err(RenderError::OutOfRange)
        ));
    }
    assert!(
        compositor
            .frame(&inputs, total - Flicks(1), &target)
            .is_ok()
    );
}

#[test]
fn a_picture_that_cannot_be_loaded_is_an_error_naming_it() {
    let (project, _) = project_with(marked_picture(320, 180));
    let none = Pictures(Default::default());
    let inputs = RenderInputs {
        project: &project,
        cues: &Default::default(),
        pictures: &none,
        footage: &topslate_render::NoFootage,
    };
    match compositor().frame(&inputs, Flicks::ZERO, &landscape(160, 90)) {
        Err(RenderError::PictureUnavailable(hash, _)) => {
            assert_eq!(Some(hash), project.sequence.scenes[0].picture)
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_cache_stays_under_its_budget_and_reloads_what_it_dropped() {
    let loads = Arc::new(AtomicUsize::new(0));
    let counter = loads.clone();
    let one = 100 * 100 * 4;
    let cache = PictureCache::new(
        2 * one,
        Box::new(move |_hash| {
            counter.fetch_add(1, Ordering::SeqCst);
            Ok(Picture {
                width: 100,
                height: 100,
                rgba: vec![7; one],
            })
        }),
    );
    for n in [1, 2, 3] {
        cache.picture(&fake_hash(n)).unwrap();
        assert!(cache.bytes() <= 2 * one, "after {n}: {}", cache.bytes());
    }
    assert_eq!(loads.load(Ordering::SeqCst), 3);
    // 2 and 3 are still held; 1 was dropped to make room and is loaded again.
    cache.picture(&fake_hash(3)).unwrap();
    cache.picture(&fake_hash(2)).unwrap();
    assert_eq!(loads.load(Ordering::SeqCst), 3);
    cache.picture(&fake_hash(1)).unwrap();
    assert_eq!(loads.load(Ordering::SeqCst), 4);
    // Asking for 2 just before made 3 the least recently used.
    cache.picture(&fake_hash(2)).unwrap();
    assert_eq!(loads.load(Ordering::SeqCst), 4);
    cache.picture(&fake_hash(3)).unwrap();
    assert_eq!(loads.load(Ordering::SeqCst), 5);
}

#[test]
fn a_failed_load_is_reported_and_not_remembered() {
    let attempts = Arc::new(AtomicUsize::new(0));
    let counter = attempts.clone();
    let cache = PictureCache::new(
        1 << 20,
        Box::new(move |hash| {
            if counter.fetch_add(1, Ordering::SeqCst) == 0 {
                Err(RenderError::PictureUnavailable(
                    hash.clone(),
                    "disk hiccup".into(),
                ))
            } else {
                Ok(Picture {
                    width: 2,
                    height: 2,
                    rgba: vec![0; 16],
                })
            }
        }),
    );
    assert!(cache.picture(&fake_hash(1)).is_err());
    assert!(cache.picture(&fake_hash(1)).is_ok());
    assert_eq!(cache.bytes(), 16);
}

#[test]
fn frame_sizes_are_even() {
    assert_eq!(
        FrameSize::new(641, 359),
        FrameSize {
            width: 640,
            height: 358
        }
    );
    assert_eq!(FrameSize::new(1920, 1080).width, 1920);
    assert_eq!(
        FrameSize::new(0, 1),
        FrameSize {
            width: 2,
            height: 2
        }
    );
}

#[test]
fn a_recycled_buffer_is_drawn_into_and_leaves_no_trace_of_what_was_in_it() {
    let (project, pictures) = project_with(marked_picture(1600, 900));
    let target = landscape(480, 270);
    let inputs = RenderInputs {
        project: &project,
        cues: &Default::default(),
        pictures: &pictures,
        footage: &topslate_render::NoFootage,
    };
    let compositor = compositor();
    let at = project.sequence.scene_start(3) + Flicks::from_frames(10, Fps::F24);
    let fresh = compositor.frame(&inputs, at, &target).unwrap();

    // A buffer full of something else, as if a frame had just been drawn in it.
    let mut used = vec![0xAB_u8; 480 * 270 * 4];
    used.reserve(4_096);
    let address = used.as_ptr();
    let capacity = used.capacity();
    let drawn = compositor.frame_into(&inputs, at, &target, used).unwrap();
    assert!(drawn == fresh, "the pixels differ from a fresh frame");
    assert_eq!(drawn.rgba.as_ptr(), address, "a new buffer was allocated");
    assert_eq!(drawn.rgba.capacity(), capacity);

    // A buffer of the wrong length, empty or too long, still works.
    for length in [0_usize, 100, 480 * 270 * 4 + 64] {
        let drawn = compositor
            .frame_into(&inputs, at, &target, vec![7; length])
            .unwrap();
        assert!(drawn == fresh, "length {length}");
    }
}
