//! Where the 9:16 window sits in a wider picture, over time.
//!
//! A position is the centre of the window across the picture, in thousandths
//! of its width (0 is the left edge, 1000 the right). Whole numbers are used
//! so that the same wishes always give the same path. The window that is
//! drawn is kept inside the picture by the compositor, whatever a path says.

use serde::{Deserialize, Serialize};

use crate::time::Flicks;

/// One point of a path: at this time into the clip, the window's centre is here.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReframeKey {
    pub at: Flicks,
    /// Thousandths of the picture's width.
    pub x: u16,
}

/// How a window follows its subject.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ReframeRules {
    /// The most the window moves in a second, in thousandths of the width.
    pub speed_per_second: u32,
    /// The window stays where it is while the subject is within this far of it.
    pub dead_zone: u32,
}

/// Turns where the window is wanted, sample by sample, into where it goes:
/// it starts where it is first wanted, stays put while the wish is inside the
/// dead zone, and otherwise moves towards it no faster than the speed limit.
/// So it never jumps.
pub fn smooth(wanted: &[u16], step: Flicks, rules: &ReframeRules) -> Vec<u16> {
    let most = (i64::from(rules.speed_per_second) * step.to_millis() / 1_000).max(1);
    let dead = i64::from(rules.dead_zone);
    let mut at = wanted.first().map_or(500, |x| i64::from(*x));
    wanted
        .iter()
        .map(|wish| {
            let away = i64::from(*wish) - at;
            if away.abs() > dead {
                // Only as far as the edge of the dead zone: the subject need not be dead centre.
                let to_go = away - away.signum() * dead;
                at += to_go.clamp(-most, most);
            }
            at.clamp(0, 1_000) as u16
        })
        .collect()
}

/// A path as keys, one for each sample, `step` apart from the start of the clip.
pub fn keys_of(path: &[u16], step: Flicks) -> Vec<ReframeKey> {
    path.iter()
        .enumerate()
        .map(|(n, x)| ReframeKey {
            at: Flicks(step.0 * n as i64),
            x: *x,
        })
        .collect()
}

/// The window's centre at `at`, as a fraction of the width: read in a straight
/// line between the two keys around it, and held before the first key and
/// after the last. `None` when there are no keys.
pub fn x_at(keys: &[ReframeKey], at: Flicks) -> Option<f32> {
    let (first, last) = (keys.first()?, keys.last()?);
    let fraction = |x: f64| (x / 1_000.0).clamp(0.0, 1.0) as f32;
    if at <= first.at {
        return Some(fraction(f64::from(first.x)));
    }
    if at >= last.at {
        return Some(fraction(f64::from(last.x)));
    }
    let next = keys.partition_point(|k| k.at <= at);
    let (a, b) = (keys[next - 1], keys[next]);
    let along = (at.0 - a.at.0) as f64 / (b.at.0 - a.at.0).max(1) as f64;
    Some(fraction(
        f64::from(a.x) + (f64::from(b.x) - f64::from(a.x)) * along,
    ))
}
