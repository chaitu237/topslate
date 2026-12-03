//! Every way a project can change.

use serde::{Deserialize, Serialize};

use crate::ids::{AssetHash, ClipId, MarkerId, SceneId, TrackId};
use crate::model::{Aspect, Clip, Marker, Project, Scene, Track};
use crate::time::{Flicks, Fps};

/// One edit. Commands are plain data: they can be stored, replayed, sent by
/// an agent, and undone by applying the inverse that [`crate::apply`] returns.
///
/// New identifiers travel inside the command, so replaying one always gives
/// the same result.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Command {
    /// Cut the scene under `at` in two.
    SplitScene {
        at: Flicks,
        left_id: SceneId,
        right_id: SceneId,
    },
    /// Lengthen or shorten a scene; later scenes move with it.
    TrimScene {
        scene: SceneId,
        delta: Flicks,
    },
    /// Move the start of a scene: a positive `delta` cuts that much off its
    /// head, a negative one gives it back. Later scenes move with it. For a
    /// clip of footage the in point moves by the same amount.
    TrimSceneHead {
        scene: SceneId,
        delta: Flicks,
    },
    /// Show a different part of the video in a footage scene: the in point
    /// moves by `delta` and the length stays.
    SlipScene {
        scene: SceneId,
        delta: Flicks,
    },
    /// Move the cut between `left` and the scene after it; total length is unchanged.
    RollEdit {
        left: SceneId,
        delta: Flicks,
    },
    MoveScene {
        scene: SceneId,
        to_index: usize,
    },
    DeleteScene {
        scene: SceneId,
    },
    /// Remove `remove` scenes at `index` and put `insert` in their place.
    SpliceScenes {
        index: usize,
        remove: usize,
        insert: Vec<Scene>,
    },
    SetSceneDuration {
        scene: SceneId,
        duration: Flicks,
    },
    SetNarration {
        scene: SceneId,
        narration: String,
    },
    SetCamera {
        scene: SceneId,
        camera_rig: String,
    },
    SetStyle {
        scene: SceneId,
        style: String,
    },
    /// Set or clear the picture a scene shows.
    SetScenePicture {
        scene: SceneId,
        picture: Option<AssetHash>,
    },
    /// Set or clear the voice recording a scene plays.
    SetSceneVoice {
        scene: SceneId,
        voice: Option<AssetHash>,
    },
    /// Add a free track (music, effects, extra pictures) at `index`.
    AddTrack {
        index: usize,
        track: Track,
    },
    /// Remove a free track together with its clips.
    RemoveTrack {
        track: TrackId,
    },
    AddClip {
        track: TrackId,
        clip: Clip,
    },
    RemoveClip {
        track: TrackId,
        clip: ClipId,
    },
    /// Add a marker. Its time is pulled inside the sequence.
    AddMarker {
        marker: Marker,
    },
    RemoveMarker {
        marker: MarkerId,
    },
    /// Put back a removed marker exactly as it was, even if scene edits have
    /// since left it past the end. This is what undoing a removal uses.
    RestoreMarker {
        marker: Marker,
    },
    /// Replace the script: title, frame rate, shape and scenes. Markers and
    /// free tracks are kept.
    ReplaceScript {
        title: String,
        fps: Fps,
        aspect: Aspect,
        scenes: Vec<Scene>,
    },
}

/// The result of a successful edit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Applied {
    pub project: Project,
    /// Applying this to `project` gives back exactly what there was before.
    pub inverse: Command,
    /// Whether the edit changed something the spec file records. Fine edits
    /// (trims, rolls, markers, media, free tracks) do not, and so do not reopen script approval.
    /// On a clip of footage a trim, roll or slip does: the spec file records its in and out points.
    pub touches_script: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum EditError {
    #[error("there is no scene with id `{0}`")]
    SceneNotFound(SceneId),
    #[error("there is no marker with id `{0}`")]
    MarkerNotFound(MarkerId),
    #[error("there is no track with id `{0}`")]
    TrackNotFound(TrackId),
    #[error("there is no clip with id `{0}`")]
    ClipNotFound(ClipId),
    #[error("the id `{0}` is already in use")]
    DuplicateId(String),
    #[error("a split must leave at least 1.2 seconds on each side")]
    SplitTooCloseToEdge,
    #[error("this scene has no scene after it")]
    NoFollowingScene,
    #[error("a project needs at least one scene")]
    LastScene,
    #[error("the edit would change nothing")]
    NoChange,
    #[error("the position is outside the sequence")]
    IndexOutOfRange,
    #[error("a scene must last between 1.2 and 600 seconds")]
    DurationOutOfRange,
    #[error("a script needs at least one scene")]
    EmptyScript,
    #[error("the clip would reach outside its video")]
    OutsideFootage,
    #[error("this scene is not a clip of footage")]
    NotFootage,
}
