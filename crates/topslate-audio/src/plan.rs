//! What plays when.

use topslate_core::{AssetHash, Flicks, Project, TrackKind};

/// One sound placed on the timeline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    pub asset: AssetHash,
    pub start: Flicks,
    /// How long it may play; a shorter source ends in silence.
    pub length: Flicks,
    /// Where in the source playing starts.
    pub source_in: Flicks,
    pub gain_millibel: i32,
    pub fade_in: Flicks,
    pub fade_out: Flicks,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MixPlan {
    pub voices: Vec<Placed>,
    pub music: Vec<Placed>,
    pub total: Flicks,
}

/// Every scene's voice at its scene (earlier by the scene's lead, for a
/// J-cut), a footage scene's own sound in its place, and every clip on an
/// audio track as music.
pub fn plan(project: &Project) -> MixPlan {
    let sequence = &project.sequence;
    let voices = sequence
        .scenes
        .iter()
        .enumerate()
        .filter_map(|(i, scene)| {
            let scene_start = sequence.scene_start(i);
            // A clip of the creator's own video plays its own sound, from its in point.
            if let Some(footage) = &scene.footage {
                return Some(Placed {
                    asset: footage.asset.clone(),
                    start: scene_start,
                    length: scene.duration,
                    source_in: footage.source_in,
                    gain_millibel: 0,
                    fade_in: Flicks::ZERO,
                    fade_out: Flicks::ZERO,
                });
            }
            let voice = scene.voice.clone()?;
            let start = Flicks((scene_start - scene.j_cut_lead).0.max(0));
            Some(Placed {
                asset: voice,
                start,
                length: scene_start + scene.duration - start,
                source_in: Flicks::ZERO,
                gain_millibel: 0,
                fade_in: Flicks::ZERO,
                fade_out: Flicks::ZERO,
            })
        })
        .collect();
    let music = sequence
        .tracks
        .iter()
        .filter(|track| track.kind == TrackKind::Audio)
        .flat_map(|track| &track.clips)
        .map(|clip| Placed {
            asset: clip.asset.clone(),
            start: clip.start,
            length: clip.duration,
            source_in: clip.source_in,
            gain_millibel: clip.gain_millibel,
            fade_in: clip.fade_in,
            fade_out: clip.fade_out,
        })
        .collect();
    MixPlan {
        voices,
        music,
        total: sequence.total_duration(),
    }
}
