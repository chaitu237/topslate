//! The project model.
//!
//! Scenes are contiguous by construction: a scene stores how long it is, never
//! where it starts. Its start is the sum of the scenes before it, so the
//! picture track can have no gaps and no overlaps.

use serde::{Deserialize, Serialize};

use crate::ids::{AssetHash, ClipId, MarkerId, SceneId, TrackId};
use crate::time::{Flicks, Fps};

/// 1.2 seconds. No scene may be shorter.
pub const MIN_SCENE_DURATION: Flicks = Flicks(846_720_000);
/// 600 seconds. No scene may be longer.
pub const MAX_SCENE_DURATION: Flicks = Flicks(423_360_000_000);

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Aspect {
    #[serde(rename = "16:9")]
    Landscape,
    #[serde(rename = "9:16")]
    Vertical,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub title: String,
    pub fps: Fps,
    pub aspect: Aspect,
    pub sequence: Sequence,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sequence {
    pub scenes: Vec<Scene>,
    pub markers: Vec<Marker>,
    /// Free tracks beside the scenes. Types only for now; editing arrives later.
    #[serde(default)]
    pub tracks: Vec<Track>,
}

/// A linked group of picture, voice and captions that edit together.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scene {
    pub id: SceneId,
    pub title: String,
    pub narration: String,
    /// How long the scene plays on the timeline.
    pub duration: Flicks,
    /// How long the script asks for. Fine trims change `duration`, not this.
    pub target_duration: Flicks,
    pub camera_rig: String,
    pub style: String,
    pub callout: Option<String>,
    pub picture: Option<AssetHash>,
    pub voice: Option<AssetHash>,
    /// How far the voice leads the picture cut.
    pub j_cut_lead: Flicks,
    /// When set, the scene is a clip of the creator's own video: its picture
    /// and sound, from `source_in` for `duration`, in place of a made picture
    /// and voice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub footage: Option<Footage>,
}

/// A clip of an imported video.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Footage {
    /// The name the spec file uses for the video.
    pub file: String,
    pub asset: AssetHash,
    /// Where in the video the clip starts.
    pub source_in: Flicks,
    /// How long the whole video is. No edit may take the clip past it.
    pub source_length: Flicks,
    /// Where the person pinned the 9:16 window, as keys timed from the start
    /// of the clip. Empty: the window follows an estimate of the subject.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reframe: Vec<crate::reframe::ReframeKey>,
}

impl Footage {
    /// Moves the clip's start by `delta` within its video. The window's keys
    /// keep their place in the video, so their times from the clip's start
    /// move the other way.
    pub fn move_in(&mut self, delta: Flicks) {
        self.source_in = Flicks(self.source_in.0.saturating_add(delta.0));
        for key in &mut self.reframe {
            key.at = Flicks(key.at.0.saturating_sub(delta.0));
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkerCategory {
    Chapter,
    Hook,
    Sfx,
    Cta,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Marker {
    pub id: MarkerId,
    pub label: String,
    pub at: Flicks,
    pub category: MarkerCategory,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackKind {
    Video,
    Audio,
    Caption,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Track {
    pub id: TrackId,
    pub kind: TrackKind,
    pub clips: Vec<Clip>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Clip {
    pub id: ClipId,
    pub asset: AssetHash,
    pub start: Flicks,
    pub duration: Flicks,
    pub source_in: Flicks,
    /// Level change in hundredths of a decibel; 0 leaves the sound as it is.
    #[serde(default)]
    pub gain_millibel: i32,
    #[serde(default)]
    pub fade_in: Flicks,
    #[serde(default)]
    pub fade_out: Flicks,
}

impl Sequence {
    pub fn total_duration(&self) -> Flicks {
        self.scenes.iter().map(|s| s.duration).sum()
    }

    /// Where the scene at `index` starts: the sum of the scenes before it.
    pub fn scene_start(&self, index: usize) -> Flicks {
        self.scenes.iter().take(index).map(|s| s.duration).sum()
    }

    pub fn scene_index(&self, id: &SceneId) -> Option<usize> {
        self.scenes.iter().position(|s| &s.id == id)
    }

    /// The scene playing at `t`, with the offset inside it. `t` is clamped to
    /// the sequence, so a time past the end lands in the last scene. `None`
    /// only when there are no scenes.
    pub fn scene_at(&self, t: Flicks) -> Option<(usize, Flicks)> {
        let total = self.total_duration();
        if self.scenes.is_empty() || total <= Flicks::ZERO {
            return None;
        }
        let t = Flicks(t.0.clamp(0, total.0 - 1));
        let mut start = Flicks::ZERO;
        for (index, scene) in self.scenes.iter().enumerate() {
            let end = start + scene.duration;
            if t < end {
                return Some((index, t - start));
            }
            start = end;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::seed_project;

    #[test]
    fn seed_is_contiguous_and_24_5_seconds() {
        let p = seed_project();
        assert_eq!(p.sequence.scenes.len(), 4);
        assert_eq!(p.sequence.total_duration(), Flicks::from_millis(24_500));
        assert_eq!(p.sequence.scene_start(2), Flicks::from_millis(12_500));
    }

    #[test]
    fn scene_at_clamps() {
        let s = seed_project().sequence;
        assert_eq!(
            s.scene_at(Flicks::from_millis(2_600)),
            Some((0, Flicks::from_millis(2_600)))
        );
        assert_eq!(
            s.scene_at(Flicks::from_millis(6_000)),
            Some((1, Flicks::ZERO))
        );
        assert_eq!(s.scene_at(Flicks::from_millis(99_000)).unwrap().0, 3);
        assert_eq!(s.scene_at(Flicks(-1)), Some((0, Flicks::ZERO)));
        let empty = Sequence {
            scenes: vec![],
            markers: vec![],
            tracks: vec![],
        };
        assert_eq!(empty.scene_at(Flicks::ZERO), None);
    }

    #[test]
    fn asset_hash_rejects_anything_but_64_lower_hex() {
        assert!(AssetHash::parse(&"a".repeat(64)).is_some());
        assert!(AssetHash::parse(&"A".repeat(64)).is_none());
        assert!(AssetHash::parse("../etc/passwd").is_none());
        assert!(AssetHash::parse(&"a".repeat(63)).is_none());
    }

    #[test]
    fn project_json_round_trips_and_aspect_is_readable() {
        let p = seed_project();
        let json = serde_json::to_string(&p).unwrap();
        assert!(json.contains("\"16:9\""));
        assert_eq!(serde_json::from_str::<Project>(&json).unwrap(), p);
    }
}
