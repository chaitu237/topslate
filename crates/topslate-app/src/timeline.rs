//! The Studio screen's timeline as data: the rows a project has and where each block sits.
//!
//! It is read from the project alone, so it is the same whatever draws it. Times are whole
//! milliseconds (a screen has no use for finer ones). A row with nothing in it is left out.

use std::collections::BTreeMap;

use topslate_core::{Project, SceneId, TrackKind, WordCue};

/// What a row holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    /// The scenes, one block each, end to start.
    Scenes,
    /// The voice of each scene that has one.
    Voice,
    /// Sound laid on an audio track: music and effects.
    Sound,
    /// Captions laid on a caption track.
    Captions,
}

/// One block on a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineClip {
    /// The scene's name; empty for a block on a track, which the screen names by its row.
    pub label: String,
    pub start_millis: i64,
    pub millis: i64,
    /// The scene it belongs to, for a block that is a scene or a scene's voice.
    pub scene: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineRow {
    pub kind: RowKind,
    pub clips: Vec<TimelineClip>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Timeline {
    /// As long as the furthest block ends.
    pub millis: i64,
    pub rows: Vec<TimelineRow>,
}

/// The rows of `project`, top to bottom: scenes, voice, then each track.
pub fn timeline(project: &Project) -> Timeline {
    let scenes = &project.sequence.scenes;
    let mut rows = Vec::new();
    let mut scene_blocks = Vec::new();
    let mut voice_blocks = Vec::new();
    for (index, scene) in scenes.iter().enumerate() {
        let start = project.sequence.scene_start(index).to_millis();
        let millis = scene.duration.to_millis();
        scene_blocks.push(TimelineClip {
            label: scene.title.clone(),
            start_millis: start,
            millis,
            scene: Some(index),
        });
        if scene.voice.is_some() {
            voice_blocks.push(TimelineClip {
                label: scene.title.clone(),
                start_millis: start,
                millis,
                scene: Some(index),
            });
        }
    }
    rows.push(TimelineRow {
        kind: RowKind::Scenes,
        clips: scene_blocks,
    });
    rows.push(TimelineRow {
        kind: RowKind::Voice,
        clips: voice_blocks,
    });
    for track in &project.sequence.tracks {
        let kind = match track.kind {
            TrackKind::Audio => RowKind::Sound,
            TrackKind::Caption => RowKind::Captions,
            // A second picture row is for a later task; the scenes row is the picture.
            TrackKind::Video => continue,
        };
        rows.push(TimelineRow {
            kind,
            clips: track
                .clips
                .iter()
                .map(|clip| TimelineClip {
                    label: String::new(),
                    start_millis: clip.start.to_millis(),
                    millis: clip.duration.to_millis(),
                    scene: None,
                })
                .collect(),
        });
    }
    rows.retain(|row| !row.clips.is_empty());
    let millis = rows
        .iter()
        .flat_map(|row| &row.clips)
        .map(|c| c.start_millis + c.millis)
        .max()
        .unwrap_or(0);
    Timeline { millis, rows }
}

/// `timeline` with a captions row of the words heard in each scene's voice, placed under the voice
/// row. `cues` are timed from the start of their scene, as the store keeps them; a word is cut at
/// the end of its scene. With no words heard, the timeline is returned as it was.
pub fn with_words(
    mut timeline: Timeline,
    project: &Project,
    cues: &BTreeMap<SceneId, Vec<WordCue>>,
) -> Timeline {
    let mut words = Vec::new();
    for (index, scene) in project.sequence.scenes.iter().enumerate() {
        let Some(heard) = cues.get(&scene.id) else {
            continue;
        };
        let start = project.sequence.scene_start(index).to_millis();
        let length = scene.duration.to_millis();
        for cue in heard {
            let from = cue.start.to_millis().clamp(0, length);
            let to = cue.end.to_millis().clamp(from, length);
            if to > from {
                words.push(TimelineClip {
                    label: cue.word.clone(),
                    start_millis: start + from,
                    millis: to - from,
                    scene: Some(index),
                });
            }
        }
    }
    if words.is_empty() {
        return timeline;
    }
    let at = timeline
        .rows
        .iter()
        .position(|r| matches!(r.kind, RowKind::Sound | RowKind::Captions))
        .unwrap_or(timeline.rows.len());
    timeline.rows.insert(
        at,
        TimelineRow {
            kind: RowKind::Captions,
            clips: words,
        },
    );
    timeline
}
