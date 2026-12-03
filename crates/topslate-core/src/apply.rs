//! The one function that changes a project.

use std::collections::HashSet;

use crate::command::{Applied, Command, EditError};
use crate::ids::{SceneId, TrackId};
use crate::model::{
    Clip, MAX_SCENE_DURATION, MIN_SCENE_DURATION, Marker, Project, Scene, Sequence,
};
use crate::time::Flicks;

/// Applies `command` to `project` and returns the new project together with
/// the command that undoes it. The input is never modified; on error nothing
/// has changed.
pub fn apply(project: &Project, command: &Command) -> Result<Applied, EditError> {
    let mut next = project.clone();
    let (inverse, touches_script) = match command {
        Command::SplitScene {
            at,
            left_id,
            right_id,
        } => (
            split_scene(&mut next.sequence, *at, left_id, right_id)?,
            true,
        ),
        Command::TrimScene { scene, delta } => {
            let index = find(&next.sequence, scene)?;
            let old = next.sequence.scenes[index].duration;
            let wanted = Flicks(old.0.saturating_add(delta.0));
            let new = Flicks(wanted.0.clamp(MIN_SCENE_DURATION.0, MAX_SCENE_DURATION.0));
            if new == old {
                return Err(EditError::NoChange);
            }
            let footage = set_duration(&mut next.sequence.scenes[index], new)?;
            (
                Command::SetSceneDuration {
                    scene: scene.clone(),
                    duration: old,
                },
                footage,
            )
        }
        Command::TrimSceneHead { scene, delta } => {
            let index = find(&next.sequence, scene)?;
            if delta.0 == 0 {
                return Err(EditError::NoChange);
            }
            let target = &mut next.sequence.scenes[index];
            let new = Flicks(target.duration.0.saturating_sub(delta.0));
            if !duration_in_range(new) {
                return Err(EditError::DurationOutOfRange);
            }
            if let Some(footage) = &mut target.footage {
                footage.move_in(*delta);
            }
            let footage = set_duration(target, new)?;
            (
                Command::TrimSceneHead {
                    scene: scene.clone(),
                    delta: Flicks(-delta.0),
                },
                footage,
            )
        }
        Command::SlipScene { scene, delta } => {
            let index = find(&next.sequence, scene)?;
            let target = &mut next.sequence.scenes[index];
            let Some(footage) = &mut target.footage else {
                return Err(EditError::NotFootage);
            };
            if delta.0 == 0 {
                return Err(EditError::NoChange);
            }
            footage.source_in = Flicks(footage.source_in.0.saturating_add(delta.0));
            inside_its_video(target)?;
            (
                Command::SlipScene {
                    scene: scene.clone(),
                    delta: Flicks(-delta.0),
                },
                true,
            )
        }
        Command::RollEdit { left, delta } => roll_edit(&mut next.sequence, left, *delta)?,
        Command::MoveScene { scene, to_index } => {
            let from = find(&next.sequence, scene)?;
            if *to_index >= next.sequence.scenes.len() {
                return Err(EditError::IndexOutOfRange);
            }
            if *to_index == from {
                return Err(EditError::NoChange);
            }
            let moved = next.sequence.scenes.remove(from);
            next.sequence.scenes.insert(*to_index, moved);
            (
                Command::MoveScene {
                    scene: scene.clone(),
                    to_index: from,
                },
                true,
            )
        }
        Command::DeleteScene { scene } => {
            let index = find(&next.sequence, scene)?;
            if next.sequence.scenes.len() <= 1 {
                return Err(EditError::LastScene);
            }
            let removed = next.sequence.scenes.remove(index);
            (
                Command::SpliceScenes {
                    index,
                    remove: 0,
                    insert: vec![removed],
                },
                true,
            )
        }
        Command::SpliceScenes {
            index,
            remove,
            insert,
        } => (
            splice_scenes(&mut next.sequence, *index, *remove, insert)?,
            true,
        ),
        Command::SetSceneDuration { scene, duration } => {
            let index = find(&next.sequence, scene)?;
            if !duration_in_range(*duration) {
                return Err(EditError::DurationOutOfRange);
            }
            let old = next.sequence.scenes[index].duration;
            if old == *duration {
                return Err(EditError::NoChange);
            }
            let footage = set_duration(&mut next.sequence.scenes[index], *duration)?;
            (
                Command::SetSceneDuration {
                    scene: scene.clone(),
                    duration: old,
                },
                footage,
            )
        }
        Command::SetNarration { scene, narration } => {
            let index = find(&next.sequence, scene)?;
            let old = replace_text(&mut next.sequence.scenes[index].narration, narration)?;
            (
                Command::SetNarration {
                    scene: scene.clone(),
                    narration: old,
                },
                true,
            )
        }
        Command::SetCamera { scene, camera_rig } => {
            let index = find(&next.sequence, scene)?;
            let old = replace_text(&mut next.sequence.scenes[index].camera_rig, camera_rig)?;
            (
                Command::SetCamera {
                    scene: scene.clone(),
                    camera_rig: old,
                },
                true,
            )
        }
        Command::SetStyle { scene, style } => {
            let index = find(&next.sequence, scene)?;
            let old = replace_text(&mut next.sequence.scenes[index].style, style)?;
            (
                Command::SetStyle {
                    scene: scene.clone(),
                    style: old,
                },
                true,
            )
        }
        Command::SetScenePicture { scene, picture } => {
            let index = find(&next.sequence, scene)?;
            let slot = &mut next.sequence.scenes[index].picture;
            if slot == picture {
                return Err(EditError::NoChange);
            }
            let old = std::mem::replace(slot, picture.clone());
            (
                Command::SetScenePicture {
                    scene: scene.clone(),
                    picture: old,
                },
                false,
            )
        }
        Command::SetSceneVoice { scene, voice } => {
            let index = find(&next.sequence, scene)?;
            let slot = &mut next.sequence.scenes[index].voice;
            if slot == voice {
                return Err(EditError::NoChange);
            }
            let old = std::mem::replace(slot, voice.clone());
            (
                Command::SetSceneVoice {
                    scene: scene.clone(),
                    voice: old,
                },
                false,
            )
        }
        Command::AddTrack { index, track } => {
            let tracks = &mut next.sequence.tracks;
            if *index > tracks.len() {
                return Err(EditError::IndexOutOfRange);
            }
            if tracks.iter().any(|t| t.id == track.id) {
                return Err(EditError::DuplicateId(track.id.as_str().to_string()));
            }
            let mut track = track.clone();
            sort_clips(&mut track.clips);
            if let Some(repeat) = first_repeated_clip(&track.clips) {
                return Err(EditError::DuplicateId(repeat));
            }
            let id = track.id.clone();
            tracks.insert(*index, track);
            (Command::RemoveTrack { track: id }, false)
        }
        Command::RemoveTrack { track } => {
            let index = find_track(&next.sequence, track)?;
            let removed = next.sequence.tracks.remove(index);
            (
                Command::AddTrack {
                    index,
                    track: removed,
                },
                false,
            )
        }
        Command::AddClip { track, clip } => {
            let index = find_track(&next.sequence, track)?;
            let clips = &mut next.sequence.tracks[index].clips;
            if clips.iter().any(|c| c.id == clip.id) {
                return Err(EditError::DuplicateId(clip.id.as_str().to_string()));
            }
            clips.push(clip.clone());
            sort_clips(clips);
            (
                Command::RemoveClip {
                    track: track.clone(),
                    clip: clip.id.clone(),
                },
                false,
            )
        }
        Command::RemoveClip { track, clip } => {
            let index = find_track(&next.sequence, track)?;
            let clips = &mut next.sequence.tracks[index].clips;
            let at = clips
                .iter()
                .position(|c| &c.id == clip)
                .ok_or_else(|| EditError::ClipNotFound(clip.clone()))?;
            let removed = clips.remove(at);
            (
                Command::AddClip {
                    track: track.clone(),
                    clip: removed,
                },
                false,
            )
        }
        Command::AddMarker { marker } => {
            let total = next.sequence.total_duration();
            let mut marker = marker.clone();
            marker.at = Flicks(marker.at.0.clamp(0, total.0.max(0)));
            let id = marker.id.clone();
            insert_marker(&mut next.sequence, marker)?;
            (Command::RemoveMarker { marker: id }, false)
        }
        Command::RestoreMarker { marker } => {
            let id = marker.id.clone();
            insert_marker(&mut next.sequence, marker.clone())?;
            (Command::RemoveMarker { marker: id }, false)
        }
        Command::RemoveMarker { marker } => {
            let index = next
                .sequence
                .markers
                .iter()
                .position(|m| &m.id == marker)
                .ok_or_else(|| EditError::MarkerNotFound(marker.clone()))?;
            let removed = next.sequence.markers.remove(index);
            (Command::RestoreMarker { marker: removed }, false)
        }
        Command::ReplaceScript {
            title,
            fps,
            aspect,
            scenes,
        } => {
            if scenes.is_empty() {
                return Err(EditError::EmptyScript);
            }
            check_scenes(scenes)?;
            if &next.title == title
                && next.fps == *fps
                && next.aspect == *aspect
                && &next.sequence.scenes == scenes
            {
                return Err(EditError::NoChange);
            }
            let inverse = Command::ReplaceScript {
                title: std::mem::replace(&mut next.title, title.clone()),
                fps: std::mem::replace(&mut next.fps, *fps),
                aspect: std::mem::replace(&mut next.aspect, *aspect),
                scenes: std::mem::replace(&mut next.sequence.scenes, scenes.clone()),
            };
            (inverse, true)
        }
    };
    Ok(Applied {
        project: next,
        inverse,
        touches_script,
    })
}

fn find(sequence: &Sequence, id: &SceneId) -> Result<usize, EditError> {
    sequence
        .scene_index(id)
        .ok_or_else(|| EditError::SceneNotFound(id.clone()))
}

fn find_track(sequence: &Sequence, id: &TrackId) -> Result<usize, EditError> {
    sequence
        .tracks
        .iter()
        .position(|t| &t.id == id)
        .ok_or_else(|| EditError::TrackNotFound(id.clone()))
}

/// Clips on a track are kept ordered by start, then by id.
fn sort_clips(clips: &mut [Clip]) {
    clips.sort_by(|a, b| (a.start, a.id.as_str()).cmp(&(b.start, b.id.as_str())));
}

fn first_repeated_clip(clips: &[Clip]) -> Option<String> {
    let mut seen = HashSet::with_capacity(clips.len());
    clips
        .iter()
        .find(|c| !seen.insert(c.id.as_str()))
        .map(|c| c.id.as_str().to_string())
}

fn duration_in_range(duration: Flicks) -> bool {
    duration >= MIN_SCENE_DURATION && duration <= MAX_SCENE_DURATION
}

/// Sets how long a scene plays. A clip of footage lasts exactly from its in
/// point to its out point, so its script length follows, and it must stay
/// inside its video. Returns whether the scene is footage (the spec file
/// records such a change).
fn set_duration(scene: &mut Scene, duration: Flicks) -> Result<bool, EditError> {
    scene.duration = duration;
    if scene.footage.is_none() {
        return Ok(false);
    }
    scene.target_duration = duration;
    inside_its_video(scene)?;
    Ok(true)
}

/// A clip must start at or after the start of its video and end at or before its end.
fn inside_its_video(scene: &Scene) -> Result<(), EditError> {
    match &scene.footage {
        Some(footage)
            if footage.source_in < Flicks::ZERO
                || footage.source_in.0.saturating_add(scene.duration.0)
                    > footage.source_length.0 =>
        {
            Err(EditError::OutsideFootage)
        }
        _ => Ok(()),
    }
}

fn replace_text(slot: &mut String, new: &str) -> Result<String, EditError> {
    if slot == new {
        return Err(EditError::NoChange);
    }
    Ok(std::mem::replace(slot, new.to_string()))
}

/// Ids must be unique and every duration within the allowed range.
fn check_scenes(scenes: &[Scene]) -> Result<(), EditError> {
    let mut seen = HashSet::with_capacity(scenes.len());
    for scene in scenes {
        if !seen.insert(scene.id.as_str()) {
            return Err(EditError::DuplicateId(scene.id.as_str().to_string()));
        }
        if !duration_in_range(scene.duration) {
            return Err(EditError::DurationOutOfRange);
        }
        inside_its_video(scene)?;
    }
    Ok(())
}

fn split_scene(
    sequence: &mut Sequence,
    at: Flicks,
    left_id: &SceneId,
    right_id: &SceneId,
) -> Result<Command, EditError> {
    let (index, offset) = sequence.scene_at(at).ok_or(EditError::EmptyScript)?;
    let original = sequence.scenes[index].clone();
    let remaining = original.duration - offset;
    if offset < MIN_SCENE_DURATION || remaining < MIN_SCENE_DURATION {
        return Err(EditError::SplitTooCloseToEdge);
    }
    if left_id == right_id {
        return Err(EditError::DuplicateId(left_id.as_str().to_string()));
    }
    for id in [left_id, right_id] {
        if sequence.scene_index(id).is_some() {
            return Err(EditError::DuplicateId(id.as_str().to_string()));
        }
    }

    let (narration_left, narration_right) =
        split_narration(&original.narration, offset, original.duration);

    let left = Scene {
        id: left_id.clone(),
        title: format!("{} (Part 1)", original.title),
        narration: narration_left,
        duration: offset,
        target_duration: offset,
        ..original.clone()
    };
    let right = Scene {
        id: right_id.clone(),
        title: format!("{} (Part 2)", original.title),
        narration: narration_right,
        duration: remaining,
        target_duration: remaining,
        // The second half of a clip starts where the first half stops.
        footage: original.footage.clone().map(|mut footage| {
            footage.move_in(offset);
            footage
        }),
        ..original.clone()
    };
    sequence.scenes.splice(index..=index, [left, right]);
    Ok(Command::SpliceScenes {
        index,
        remove: 2,
        insert: vec![original],
    })
}

/// Divides narration between the two halves of a split in proportion to
/// where the cut falls. With fewer than two words there is nothing to divide:
/// the left half keeps the text and the right half is marked as a continuation.
fn split_narration(narration: &str, offset: Flicks, duration: Flicks) -> (String, String) {
    let words: Vec<&str> = narration.split_whitespace().collect();
    if words.len() < 2 {
        return (narration.to_string(), format!("{narration} (cont.)"));
    }
    let count = words.len() as i128;
    let offset = i128::from(offset.0);
    let duration = i128::from(duration.0);
    // Rounded share of the words that falls before the cut, at least one word each side.
    let rounded = (2 * count * offset + duration) / (2 * duration);
    let at = rounded.clamp(1, count - 1) as usize;
    (words[..at].join(" "), words[at..].join(" "))
}

fn roll_edit(
    sequence: &mut Sequence,
    left: &SceneId,
    delta: Flicks,
) -> Result<(Command, bool), EditError> {
    let index = find(sequence, left)?;
    if index + 1 >= sequence.scenes.len() {
        return Err(EditError::NoFollowingScene);
    }
    let a = sequence.scenes[index].duration;
    let b = sequence.scenes[index + 1].duration;
    // The cut may move left until `a` is at its minimum or `b` at its maximum,
    // and right until `b` is at its minimum or `a` at its maximum.
    let mut lowest = (MIN_SCENE_DURATION.0 - a.0).max(b.0 - MAX_SCENE_DURATION.0);
    let mut highest = (b.0 - MIN_SCENE_DURATION.0).min(MAX_SCENE_DURATION.0 - a.0);
    // A clip on the left can only grow to the end of its video; a clip on the
    // right starts earlier in its video as the cut moves left, down to its start.
    if let Some(footage) = &sequence.scenes[index].footage {
        highest = highest.min(footage.source_length.0 - footage.source_in.0 - a.0);
    }
    if let Some(footage) = &sequence.scenes[index + 1].footage {
        lowest = lowest.max(-footage.source_in.0);
    }
    if lowest > highest {
        return Err(EditError::NoChange);
    }
    let effective = delta.0.clamp(lowest, highest);
    if effective == 0 {
        return Err(EditError::NoChange);
    }
    let left_is_footage = set_duration(&mut sequence.scenes[index], Flicks(a.0 + effective))?;
    let right = &mut sequence.scenes[index + 1];
    if let Some(footage) = &mut right.footage {
        footage.move_in(Flicks(effective));
    }
    let right_is_footage = set_duration(right, Flicks(b.0 - effective))?;
    Ok((
        Command::RollEdit {
            left: left.clone(),
            delta: Flicks(-effective),
        },
        left_is_footage || right_is_footage,
    ))
}

fn splice_scenes(
    sequence: &mut Sequence,
    index: usize,
    remove: usize,
    insert: &[Scene],
) -> Result<Command, EditError> {
    let end = index
        .checked_add(remove)
        .ok_or(EditError::IndexOutOfRange)?;
    if end > sequence.scenes.len() {
        return Err(EditError::IndexOutOfRange);
    }
    if remove == 0 && insert.is_empty() {
        return Err(EditError::NoChange);
    }
    let mut scenes = sequence.scenes.clone();
    let removed: Vec<Scene> = scenes.splice(index..end, insert.iter().cloned()).collect();
    if scenes.is_empty() {
        return Err(EditError::LastScene);
    }
    check_scenes(&scenes)?;
    if scenes == sequence.scenes {
        return Err(EditError::NoChange);
    }
    sequence.scenes = scenes;
    Ok(Command::SpliceScenes {
        index,
        remove: insert.len(),
        insert: removed,
    })
}

/// Inserts keeping markers ordered by time, then by id.
fn insert_marker(sequence: &mut Sequence, marker: Marker) -> Result<(), EditError> {
    if sequence.markers.iter().any(|m| m.id == marker.id) {
        return Err(EditError::DuplicateId(marker.id.as_str().to_string()));
    }
    let position = sequence
        .markers
        .partition_point(|m| (m.at, m.id.as_str()) < (marker.at, marker.id.as_str()));
    sequence.markers.insert(position, marker);
    Ok(())
}
