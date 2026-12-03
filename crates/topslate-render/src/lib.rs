//! The compositor: one function from a project and a time to a frame.
//!
//! Preview, thumbnails and export all call the same function, which is what
//! keeps what is seen while editing identical to what is exported. The same
//! project, pictures and time always give the same bytes.

mod cache;
mod callout;
mod captions;
mod cpu;
mod geometry;
mod paint;
mod text;

use std::collections::BTreeMap;
use std::sync::Arc;

use topslate_core::{Aspect, AssetHash, Flicks, Fps, Project, SceneId, WordCue};
use topslate_media::Picture;

pub use cache::PictureCache;
pub use captions::{CaptionLine, caption_lines, contrast_ratio};
pub use cpu::CpuCompositor;
pub use text::{Fonts, packed_font_bytes, uncovered_characters, unpacked_fonts};

/// A frame's width and height in pixels. Both are always even, as video
/// encoders require.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct FrameSize {
    pub width: u32,
    pub height: u32,
}

impl FrameSize {
    /// Rounds odd numbers down; nothing is smaller than 2 by 2.
    pub fn new(width: u32, height: u32) -> FrameSize {
        let even = |side: u32| (side - side % 2).max(2);
        FrameSize {
            width: even(width),
            height: even(height),
        }
    }
}

/// One finished frame: opaque, four bytes per pixel, rows from the top.
#[derive(Clone, PartialEq, Eq)]
pub struct Frame {
    pub size: FrameSize,
    pub rgba: Vec<u8>,
}

impl std::fmt::Debug for Frame {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Frame({}x{})", self.size.width, self.size.height)
    }
}

/// What to render for.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub size: FrameSize,
    /// Decides where captions and callouts may sit.
    pub aspect: Aspect,
    /// Draw the safe-zone guides. For preview only, never for export.
    pub guides: bool,
}

/// Where the compositor gets decoded pictures from.
pub trait PictureSource: Send + Sync {
    fn picture(&self, asset: &AssetHash) -> Result<Arc<Picture>, RenderError>;
}

/// Where the compositor gets the frames of the creator's own videos from.
pub trait FootageSource: Send + Sync {
    /// The frame of `asset` shown `at` this far into the file, as a picture
    /// that covers a frame of `size`. `fps` is the rate frames are asked for
    /// at, so a source can decode ahead.
    fn frame(
        &self,
        asset: &AssetHash,
        at: Flicks,
        fps: Fps,
        size: FrameSize,
    ) -> Result<Arc<Picture>, RenderError>;
}

/// For projects with no footage scenes: every request is an error.
pub struct NoFootage;

impl FootageSource for NoFootage {
    fn frame(
        &self,
        asset: &AssetHash,
        _: Flicks,
        _: Fps,
        _: FrameSize,
    ) -> Result<Arc<Picture>, RenderError> {
        Err(RenderError::PictureUnavailable(
            asset.clone(),
            "videos cannot be read here".to_string(),
        ))
    }
}

/// Everything a frame depends on.
pub struct RenderInputs<'a> {
    pub project: &'a Project,
    /// Word timings per scene, measured from the start of the scene.
    pub cues: &'a BTreeMap<SceneId, Vec<WordCue>>,
    pub pictures: &'a dyn PictureSource,
    pub footage: &'a dyn FootageSource,
}

/// Bumped by any change to this crate that can change a frame. Encoded scenes
/// are kept and reused under a key that includes it, so a stale number means
/// old pictures in new videos. A test fails until it is bumped.
pub const COMPOSITOR_VERSION: u32 = 6;

pub trait Compositor: Send + Sync {
    /// Like [`frame`](Self::frame), drawing into `buffer` (anything in it is overwritten) so a
    /// caller that draws many frames can reuse one allocation. The returned frame's pixels
    /// are the same as `frame` gives.
    fn frame_into(
        &self,
        inputs: &RenderInputs<'_>,
        at: Flicks,
        target: &Target,
        buffer: Vec<u8>,
    ) -> Result<Frame, RenderError> {
        drop(buffer);
        self.frame(inputs, at, target)
    }

    /// Text that changes whenever this compositor would draw the same inputs
    /// differently: its version and the data it draws with.
    fn fingerprint(&self) -> String;

    /// The frame shown at time `at`.
    fn frame(
        &self,
        inputs: &RenderInputs<'_>,
        at: Flicks,
        target: &Target,
    ) -> Result<Frame, RenderError>;
}

#[derive(Clone, Debug, thiserror::Error)]
pub enum RenderError {
    #[error("the picture {0} could not be used: {1}")]
    PictureUnavailable(AssetHash, String),
    #[error("a font could not be used: {0}")]
    Font(String),
    #[error("the time is outside the video")]
    OutOfRange,
}
