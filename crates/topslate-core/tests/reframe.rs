//! D8: the path of the 9:16 window across a wider picture.

use topslate_core::Flicks;
use topslate_core::reframe::{ReframeKey, ReframeRules, keys_of, smooth, x_at};

fn ms(value: i64) -> Flicks {
    Flicks::from_millis(value)
}

/// A fifth of a second between samples; the window may cross 15% of the picture a second and
/// ignores wishes within 5% of where it is.
const STEP_MS: i64 = 200;
fn rules() -> ReframeRules {
    ReframeRules {
        speed_per_second: 150,
        dead_zone: 50,
    }
}

fn largest_step(path: &[u16]) -> u16 {
    path.windows(2)
        .map(|w| w[0].abs_diff(w[1]))
        .max()
        .unwrap_or(0)
}

#[test]
fn the_window_follows_a_steady_move_and_no_step_is_larger_than_the_speed_limit() {
    // Wanted: from 20% to 80% of the width over eight seconds.
    let wanted: Vec<u16> = (0..=40).map(|n| 200 + n * 15).collect();
    let path = smooth(&wanted, ms(STEP_MS), &rules());
    assert_eq!(path.len(), wanted.len());
    assert_eq!(path[0], 200);
    // 150 a second is 30 a step.
    assert!(largest_step(&path) <= 30, "{path:?}");
    assert!(
        path.windows(2).all(|w| w[1] >= w[0]),
        "it never turns back: {path:?}"
    );
    // It ends where the subject is, give or take the dead zone.
    assert!(path[40].abs_diff(800) <= 50, "{path:?}");
}

#[test]
fn a_sudden_jump_is_followed_slowly_and_small_movements_do_not_move_the_window() {
    // The subject jumps from the left to the right at once.
    let mut wanted = vec![200_u16; 10];
    wanted.extend(vec![800_u16; 40]);
    let path = smooth(&wanted, ms(STEP_MS), &rules());
    assert!(largest_step(&path) <= 30, "{path:?}");
    assert!(path[49].abs_diff(800) <= 50, "{path:?}");
    // A subject that wobbles within the dead zone leaves the window where it is.
    let wobble: Vec<u16> = (0..50).map(|n| [500, 530, 460, 545, 480][n % 5]).collect();
    let path = smooth(&wobble, ms(STEP_MS), &rules());
    assert!(path.iter().all(|x| *x == path[0]), "{path:?}");
    // A still wish gives a still window.
    assert_eq!(smooth(&[640; 20], ms(STEP_MS), &rules()), vec![640; 20]);
    assert!(smooth(&[], ms(STEP_MS), &rules()).is_empty());
}

#[test]
fn a_path_is_read_between_its_keys_and_held_before_and_after_them() {
    let keys = keys_of(&[200, 400, 400, 1000], ms(STEP_MS));
    assert_eq!(keys.len(), 4);
    assert_eq!(
        keys[3],
        ReframeKey {
            at: ms(600),
            x: 1000
        }
    );
    assert_eq!(x_at(&keys, ms(0)), Some(0.2));
    assert_eq!(x_at(&keys, ms(100)), Some(0.3));
    assert_eq!(x_at(&keys, ms(300)), Some(0.4));
    assert_eq!(x_at(&keys, ms(500)), Some(0.7));
    // Outside the keys the nearest one holds, and the value never leaves the picture.
    assert_eq!(x_at(&keys, ms(-5_000)), Some(0.2));
    assert_eq!(x_at(&keys, ms(90_000)), Some(1.0));
    assert_eq!(x_at(&[], ms(0)), None);
    // One key pins the window for the whole clip.
    let pinned = [ReframeKey {
        at: ms(2_000),
        x: 250,
    }];
    assert_eq!(x_at(&pinned, ms(0)), Some(0.25));
    assert_eq!(x_at(&pinned, ms(9_000)), Some(0.25));
}
