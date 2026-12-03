//! Reads media through FFmpeg and ffprobe, run as separate helper processes.
//!
//! Why separate processes: a damaged or hostile file can crash the helper
//! without taking the program down, the memory used for decoding is given
//! back when the helper exits, and the helper can be killed when it takes too
//! long. Every call here has a time limit, files are recognised by their
//! contents rather than their names, and arguments are passed as a list,
//! never through a shell.

mod helper;
mod process;
mod sniff;

use std::time::Duration;

use serde::{Deserialize, Serialize};
use topslate_core::Flicks;

pub use helper::{AudioStream, Ffmpeg, VideoStream};

/// The picture formats a video file may use.
pub const VIDEO_CODECS: [&str; 3] = ["h264", "hevc", "prores"];

/// What the helper may consume before it is stopped.
#[derive(Clone, Debug)]
pub struct Limits {
    /// Reading a file's description, and asking the helper about itself.
    pub probe: Duration,
    /// Decoding one picture.
    pub still: Duration,
    /// Reading one sound file from start to end.
    pub audio: Duration,
    /// Making a proxy of one video.
    pub proxy: Duration,
    pub max_file_bytes: u64,
    /// Width times height.
    pub max_pixels: u64,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            probe: Duration::from_secs(10),
            still: Duration::from_secs(30),
            audio: Duration::from_secs(30 * 60),
            proxy: Duration::from_secs(3 * 60 * 60),
            max_file_bytes: 20 * 1024 * 1024 * 1024,
            max_pixels: 8192 * 8192,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    Still,
    Video,
    Audio,
}

/// What the helper found out about a file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Probe {
    pub kind: MediaKind,
    pub codec: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub duration: Option<Flicks>,
    pub channels: Option<u32>,
    pub sample_rate: Option<u32>,
    /// More about a video file. Absent for pictures and sound, and in records
    /// written before version 1.1 of this format.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video: Option<VideoDetails>,
}

impl Probe {
    /// The picture's size as it is shown, after any rotation a phone recorded.
    pub fn display_size(&self) -> Option<(u32, u32)> {
        let (width, height) = (self.width?, self.height?);
        match self.video.as_ref().map(|v| v.rotation) {
            Some(90 | 270) => Some((height, width)),
            _ => Some((width, height)),
        }
    }
}

/// What the helper found out about a video file beyond its size and length.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VideoDetails {
    /// `mp4` or `mov`.
    pub container: String,
    /// Frames a second, as a fraction (numerator, denominator).
    pub frame_rate: (u32, u32),
    /// The frames are not evenly spaced (common in phone recordings).
    pub variable_rate: bool,
    /// Degrees the picture is turned when shown: 0, 90, 180 or 270.
    pub rotation: u32,
    pub audio_tracks: u32,
}

/// One stream inside a file, as the helper reports it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamInfo {
    /// "video" or "audio".
    pub kind: String,
    pub codec: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub duration: Option<Flicks>,
    pub frames: Option<u64>,
}

/// A decoded picture: opaque, four bytes per pixel (red, green, blue, 255),
/// rows from the top.
#[derive(Clone, PartialEq, Eq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Picture({}x{})", self.width, self.height)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum MediaError {
    #[error("the media helper was not found: {0}")]
    HelperMissing(String),
    #[error("this media helper must not be shipped: {0}")]
    HelperNotShippable(String),
    #[error("not a usable media file: {0}")]
    NotMedia(String),
    #[error("too large: {0}")]
    TooLarge(String),
    #[error("the media helper took too long while {0}")]
    TimedOut(&'static str),
    #[error("the media helper failed: {0}")]
    Failed(String),
    #[error("a file operation failed: {0}")]
    Io(#[from] std::io::Error),
}
