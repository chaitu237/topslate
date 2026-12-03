//! Pure project logic. Nothing in this crate touches files, the network or the clock.

pub mod align;
mod apply;
pub mod captions;
pub mod command;
pub mod diff;
pub mod highlights;
pub mod hinglish;
pub mod ids;
pub mod model;
pub mod money;
pub mod reframe;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
pub mod time;
pub mod transcript;
pub mod validate;

pub use align::{Alignment, Mismatch, align_to_script};
pub use apply::apply;
pub use captions::{
    ReadTime, ReadingRates, Script, WordCue, estimate_word_cues, min_read_time, read_time,
    script_of,
};
pub use command::{Applied, Command, EditError};
pub use diff::{ProjectDiff, diff};
pub use ids::{AssetHash, ClipId, MarkerId, SceneId, TrackId};
pub use model::{
    Aspect, Clip, Footage, MAX_SCENE_DURATION, MIN_SCENE_DURATION, Marker, MarkerCategory, Project,
    Scene, Sequence, Track, TrackKind,
};
pub use money::Micros;
pub use time::{FLICKS_PER_SECOND, Flicks, Fps, SampleRate, even_dimensions};
pub use validate::{Problem, ProblemKind, Severity, validate};
