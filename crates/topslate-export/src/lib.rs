//! Turns a project into a finished video.
//!
//! An export runs in two passes. The first mixes the sound to a work file
//! while measuring its loudness. The second renders frames on several
//! threads, hands them to the encoder in order, and adds the sound with the
//! one gain that brings it to the target. The file is written under a hidden
//! temporary name, checked (length, streams, size, loudness), and only then
//! given its final name. A cancel or a failure removes everything it wrote.

mod check;
mod copycut;
mod encode;
mod footage;
mod pool;
mod subtitles;
mod timeline;
mod yuv;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::Serialize;
use topslate_audio::{AudioError, AudioSource, Loudness};
use topslate_core::{AssetHash, Flicks, Problem};
use topslate_data::{AudioLevels, ExportPreset};
use topslate_media::{Ffmpeg, MediaError};
use topslate_render::{Compositor, RenderError, RenderInputs};

pub use encode::export;
pub use footage::FootageFrames;
pub use subtitles::{srt, vtt};
pub use timeline::{Sources, TimelineError, edl, otio};
pub use yuv::rgba_to_yuv420;

/// Stops an export from another thread. Cheap to clone.
#[derive(Clone, Debug, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    pub fn new() -> Cancel {
        Cancel::default()
    }
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// Everything one export needs.
pub struct ExportRequest<'a> {
    pub inputs: RenderInputs<'a>,
    pub compositor: &'a dyn Compositor,
    pub audio: &'a dyn AudioSource,
    pub levels: &'a AudioLevels,
    pub preset: &'a ExportPreset,
    pub target_lufs: i8,
    /// For the caption files: the same phrase length the picture uses.
    pub max_caption_chars: usize,
    /// The most threads that draw frames at once (the export uses fewer on a smaller machine).
    pub max_draw_threads: usize,
    pub out_dir: &'a Path,
    /// The finished files are `<base_name>.<preset>.mp4`, `.srt` and `.vtt`.
    pub base_name: &'a str,
    /// Where the sound mix is kept while the video is encoded.
    pub work_dir: &'a Path,
    /// Where each scene's encoded pictures are kept between exports.
    pub segment_dir: &'a Path,
    pub cancel: &'a Cancel,
    /// Called with (frames done, frames in all).
    pub progress: &'a (dyn Fn(u64, u64) + Sync),
    /// Asks for the picture to be copied from the footage where it can be, not drawn again. It
    /// says where each video file is. `None`: always draw.
    pub copy_from: Option<FilesOf<'a>>,
}

/// Says where a video file is.
pub type FilesOf<'a> = &'a (dyn Fn(&AssetHash) -> Option<PathBuf> + Sync);

/// What happened to the picture when a copy was asked for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CopyReport {
    /// The picture was copied from the footage, key frame to key frame.
    pub copied: bool,
    /// When it was not: why, in plain words, one line each.
    pub reasons: Vec<String>,
    /// Frames drawn again (those before the first key frame of each clip).
    pub reencoded_frames: u64,
    /// Frames copied as they were.
    pub copied_frames: u64,
}

/// One check made on the finished file.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Check {
    pub name: &'static str,
    pub passed: bool,
    pub detail: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ExportReport {
    pub preset: String,
    pub video: PathBuf,
    pub srt: PathBuf,
    pub vtt: PathBuf,
    pub frames: u64,
    pub duration: Flicks,
    /// Measured on the finished file, not on the mix before encoding.
    pub loudness: Loudness,
    pub checks: Vec<Check>,
    pub elapsed: Duration,
    /// Present only when a copy was asked for.
    pub copy: Option<CopyReport>,
}

impl ExportReport {
    /// How many seconds of video were made per second of work.
    pub fn speed(&self) -> f64 {
        let length = self.duration.0 as f64 / topslate_core::FLICKS_PER_SECOND as f64;
        length / self.elapsed.as_secs_f64().max(1e-9)
    }

    pub fn passed(&self) -> bool {
        self.checks.iter().all(|c| c.passed)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    #[error("the export was cancelled")]
    Cancelled,
    #[error("the project cannot be exported yet: {}", .0.iter().map(|p| p.message.as_str()).collect::<Vec<_>>().join(" "))]
    Blocked(Vec<Problem>),
    #[error(transparent)]
    Render(#[from] RenderError),
    #[error(transparent)]
    Audio(#[from] AudioError),
    #[error(transparent)]
    Media(#[from] MediaError),
    #[error("the encoder failed: {0}")]
    Encoder(String),
    #[error("a file operation failed: {0}")]
    Io(#[from] std::io::Error),
}

/// Sound read from files through the media helper.
pub struct FileAudio<F> {
    ffmpeg: Ffmpeg,
    path: F,
}

impl<F: Fn(&AssetHash) -> Option<PathBuf>> FileAudio<F> {
    /// `path` says where an asset's file is.
    pub fn new(ffmpeg: Ffmpeg, path: F) -> FileAudio<F> {
        FileAudio { ffmpeg, path }
    }
}

impl<F: Fn(&AssetHash) -> Option<PathBuf>> AudioSource for FileAudio<F> {
    fn open(&self, asset: &AssetHash) -> Result<Box<dyn std::io::Read + Send>, AudioError> {
        let path = (self.path)(asset)
            .ok_or_else(|| AudioError::Source(asset.clone(), "the file is missing".into()))?;
        match self.ffmpeg.decode_audio(&path) {
            Ok(stream) => Ok(Box::new(stream)),
            // A video recorded without sound plays as silence.
            Err(MediaError::NotMedia(_))
                if self
                    .ffmpeg
                    .probe(&path)
                    .is_ok_and(|p| p.video.is_some() && p.sample_rate.is_none()) =>
            {
                Ok(Box::new(std::io::empty()))
            }
            Err(e) => Err(AudioError::Source(asset.clone(), e.to_string())),
        }
    }
}
