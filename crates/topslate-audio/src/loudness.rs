//! Loudness to EBU R128.

use ebur128::{EbuR128, Mode};
use serde::Serialize;

use crate::{CHANNELS, RATE};

/// What the meter found.
#[derive(Copy, Clone, Debug, PartialEq, Serialize)]
pub struct Loudness {
    /// Integrated loudness, LUFS. Minus infinity for silence.
    pub integrated_lufs: f64,
    /// Highest true peak of either channel, dBTP.
    pub true_peak_dbtp: f64,
    /// Loudness range, LU.
    pub range_lu: f64,
}

/// Measures a stream of 48 kHz stereo frames.
pub struct Meter {
    inner: EbuR128,
}

impl Default for Meter {
    fn default() -> Meter {
        Meter::new()
    }
}

impl Meter {
    pub fn new() -> Meter {
        Meter {
            inner: EbuR128::new(CHANNELS as u32, RATE, Mode::I | Mode::LRA | Mode::TRUE_PEAK)
                .expect("two channels at 48 kHz are supported"),
        }
    }

    /// Adds interleaved frames.
    pub fn add(&mut self, frames: &[f32]) {
        // Only an odd number of values can fail, and that cannot happen
        // with whole frames; a stray half-frame is dropped.
        let whole = frames.len() - frames.len() % CHANNELS;
        let _ = self.inner.add_frames_f32(&frames[..whole]);
    }

    pub fn finish(self) -> Loudness {
        let peak = (0..CHANNELS as u32)
            .filter_map(|c| self.inner.true_peak(c).ok())
            .fold(0.0_f64, f64::max);
        Loudness {
            integrated_lufs: self
                .inner
                .loudness_global()
                .ok()
                .filter(|v| v.is_finite())
                .unwrap_or(f64::NEG_INFINITY),
            true_peak_dbtp: if peak > 0.0 {
                20.0 * peak.log10()
            } else {
                f64::NEG_INFINITY
            },
            range_lu: self.inner.loudness_range().unwrap_or(0.0),
        }
    }
}

/// The gain, in decibels, that brings `measured` to `target_lufs` without
/// lifting its true peak above `ceiling_dbtp`. Silence gets none.
pub fn gain_db_for(measured: &Loudness, target_lufs: i8, ceiling_dbtp: f64) -> f64 {
    if !measured.integrated_lufs.is_finite() {
        return 0.0;
    }
    let wanted = f64::from(target_lufs) - measured.integrated_lufs;
    if measured.true_peak_dbtp.is_finite() {
        wanted.min(ceiling_dbtp - measured.true_peak_dbtp)
    } else {
        wanted
    }
}
