//! Exact integer time.
//!
//! One second is 705,600,000 flicks. That number divides evenly by every frame
//! rate and audio sample rate the studio supports, so a frame boundary and a
//! sample boundary are always whole numbers and nothing drifts.

use std::iter::Sum;
use std::ops::{Add, AddAssign, Neg, Sub, SubAssign};

use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error as _};

pub const FLICKS_PER_SECOND: i64 = 705_600_000;
const FLICKS_PER_MILLI: i64 = FLICKS_PER_SECOND / 1_000;

/// A point in time or a duration, in flicks.
#[derive(
    Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Flicks(pub i64);

impl Flicks {
    pub const ZERO: Flicks = Flicks(0);

    pub const fn from_millis(ms: i64) -> Flicks {
        Flicks(ms * FLICKS_PER_MILLI)
    }

    /// Whole milliseconds, rounded towards negative infinity.
    pub const fn to_millis(self) -> i64 {
        self.0.div_euclid(FLICKS_PER_MILLI)
    }

    pub fn from_frames(frames: i64, fps: Fps) -> Flicks {
        Flicks(frames * (FLICKS_PER_SECOND / fps.as_i64()))
    }

    /// The frame this time falls in. Times before zero are frame 0.
    pub fn to_frames(self, fps: Fps) -> i64 {
        if self.0 <= 0 {
            return 0;
        }
        self.0 / (FLICKS_PER_SECOND / fps.as_i64())
    }

    pub fn from_samples(samples: i64, rate: SampleRate) -> Flicks {
        Flicks(samples * (FLICKS_PER_SECOND / rate.as_i64()))
    }

    /// The sample this time falls in. Times before zero are sample 0.
    pub fn to_samples(self, rate: SampleRate) -> i64 {
        if self.0 <= 0 {
            return 0;
        }
        self.0 / (FLICKS_PER_SECOND / rate.as_i64())
    }

    /// `HH:MM:SS:FF` at the given frame rate.
    pub fn timecode(self, fps: Fps) -> String {
        let rate = fps.as_i64();
        let total_frames = self.to_frames(fps);
        let frames = total_frames % rate;
        let total_seconds = total_frames / rate;
        let seconds = total_seconds % 60;
        let minutes = (total_seconds / 60) % 60;
        let hours = total_seconds / 3_600;
        format!("{hours:02}:{minutes:02}:{seconds:02}:{frames:02}")
    }
}

impl Add for Flicks {
    type Output = Flicks;
    fn add(self, rhs: Flicks) -> Flicks {
        Flicks(self.0 + rhs.0)
    }
}

impl Sub for Flicks {
    type Output = Flicks;
    fn sub(self, rhs: Flicks) -> Flicks {
        Flicks(self.0 - rhs.0)
    }
}

impl AddAssign for Flicks {
    fn add_assign(&mut self, rhs: Flicks) {
        self.0 += rhs.0;
    }
}

impl SubAssign for Flicks {
    fn sub_assign(&mut self, rhs: Flicks) {
        self.0 -= rhs.0;
    }
}

impl Neg for Flicks {
    type Output = Flicks;
    fn neg(self) -> Flicks {
        Flicks(-self.0)
    }
}

impl Sum for Flicks {
    fn sum<I: Iterator<Item = Flicks>>(iter: I) -> Flicks {
        Flicks(iter.map(|f| f.0).sum())
    }
}

/// The frame rates the studio supports. Stored as the plain integer.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Fps {
    F24,
    F25,
    F30,
    F48,
    F50,
    F60,
}

impl Fps {
    pub const ALL: [Fps; 6] = [Fps::F24, Fps::F25, Fps::F30, Fps::F48, Fps::F50, Fps::F60];

    pub const fn as_i64(self) -> i64 {
        match self {
            Fps::F24 => 24,
            Fps::F25 => 25,
            Fps::F30 => 30,
            Fps::F48 => 48,
            Fps::F50 => 50,
            Fps::F60 => 60,
        }
    }

    pub fn from_i64(value: i64) -> Option<Fps> {
        Fps::ALL.into_iter().find(|fps| fps.as_i64() == value)
    }
}

impl Serialize for Fps {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_i64(self.as_i64())
    }
}

impl<'de> Deserialize<'de> for Fps {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Fps, D::Error> {
        let value = i64::deserialize(deserializer)?;
        Fps::from_i64(value)
            .ok_or_else(|| D::Error::custom(format!("unsupported frame rate {value}")))
    }
}

/// The audio sample rates the studio supports.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum SampleRate {
    Hz44100,
    Hz48000,
}

impl SampleRate {
    pub const fn as_i64(self) -> i64 {
        match self {
            SampleRate::Hz44100 => 44_100,
            SampleRate::Hz48000 => 48_000,
        }
    }
}

/// Video encoders reject odd widths and heights. Rounds each down to an even
/// number, never below 2.
pub fn even_dimensions(width: u32, height: u32) -> (u32, u32) {
    (width.max(2) & !1, height.max(2) & !1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flicks_divide_every_supported_rate() {
        for r in [24, 25, 30, 48, 50, 60, 100, 120, 44_100, 48_000, 96_000] {
            assert_eq!(FLICKS_PER_SECOND % r, 0, "rate {r}");
        }
    }

    #[test]
    fn millis_round_trip() {
        assert_eq!(Flicks::from_millis(2_500).0, 1_764_000_000);
        assert_eq!(Flicks::from_millis(2_500).to_millis(), 2_500);
    }

    #[test]
    fn frames_and_timecode() {
        assert_eq!(
            Flicks::from_frames(25, Fps::F24).timecode(Fps::F24),
            "00:00:01:01"
        );
        assert_eq!(
            Flicks::from_frames(24 * 3_661, Fps::F24).timecode(Fps::F24),
            "01:01:01:00"
        );
        assert_eq!(Flicks(-5).to_frames(Fps::F30), 0);
    }

    #[test]
    fn samples_are_exact() {
        assert_eq!(
            Flicks::from_samples(48_000, SampleRate::Hz48000),
            Flicks(FLICKS_PER_SECOND)
        );
        assert_eq!(
            Flicks(FLICKS_PER_SECOND).to_samples(SampleRate::Hz44100),
            44_100
        );
    }

    #[test]
    fn even_dimensions_round_down() {
        assert_eq!(even_dimensions(1081, 1921), (1080, 1920));
        assert_eq!(even_dimensions(1920, 1080), (1920, 1080));
        assert_eq!(even_dimensions(1, 0), (2, 2));
    }

    #[test]
    fn fps_serializes_as_integer() {
        assert_eq!(serde_json::to_string(&Fps::F24).unwrap(), "24");
        assert_eq!(serde_json::from_str::<Fps>("60").unwrap(), Fps::F60);
        assert!(serde_json::from_str::<Fps>("23").is_err());
    }
}
