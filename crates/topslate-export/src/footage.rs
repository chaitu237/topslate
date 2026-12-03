//! Frames of the creator's own videos, decoded through the media helper.
//!
//! Frames of a clip are asked for almost in order, by several drawing threads
//! a few frames apart. So each video is decoded as one stream running forward,
//! with the latest frames kept for the threads that are a little behind. A
//! request the stream cannot reach (a jump back, or far ahead) starts it again
//! at that time.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use topslate_core::{AssetHash, Flicks, Fps};
use topslate_media::{Ffmpeg, Picture, VideoStream};
use topslate_render::{FootageSource, FrameSize, RenderError};

/// Decoded frames kept per video. Drawing threads run at most a few frames
/// apart, so this is enough for all of them; at 1920×1080 it is about 200 MB.
const KEPT: usize = 24;
/// A request this many frames ahead is reached by decoding on; one further
/// ahead starts the stream again there.
const REACH: u64 = 48;

type PathOf = Box<dyn Fn(&AssetHash) -> Option<PathBuf> + Send + Sync>;

pub struct FootageFrames {
    ffmpeg: Ffmpeg,
    path: PathOf,
    streams: Mutex<HashMap<(AssetHash, FrameSize), Decoding>>,
}

struct Decoding {
    video: VideoStream,
    /// The time in the file of frame 0 of this stream.
    origin: Flicks,
    frame_length: Flicks,
    /// The number of the next frame the stream gives.
    next: u64,
    kept: BTreeMap<u64, Arc<Picture>>,
    /// The size frames are decoded at: the video's shape, covering the frame.
    width: u32,
    height: u32,
    /// The video has no more frames; its last one is shown from here on.
    ended: Option<Arc<Picture>>,
}

impl FootageFrames {
    /// `path` says where a video's file is.
    pub fn new(ffmpeg: Ffmpeg, path: PathOf) -> FootageFrames {
        FootageFrames {
            ffmpeg,
            path,
            streams: Mutex::new(HashMap::new()),
        }
    }

    fn start(
        &self,
        asset: &AssetHash,
        at: Flicks,
        fps: Fps,
        size: FrameSize,
    ) -> Result<Decoding, String> {
        let path = (self.path)(asset).ok_or("the file is missing from the project")?;
        let probe = self.ffmpeg.probe(&path).map_err(|e| e.to_string())?;
        let (shown_w, shown_h) = probe.display_size().ok_or("it has no picture")?;
        let (width, height) = cover(shown_w, shown_h, size.width, size.height);
        let video = self
            .ffmpeg
            .decode_video(&path, at, fps.as_i64() as u32, width, height)
            .map_err(|e| e.to_string())?;
        Ok(Decoding {
            video,
            origin: at,
            frame_length: Flicks::from_frames(1, fps),
            next: 0,
            kept: BTreeMap::new(),
            width,
            height,
            ended: None,
        })
    }
}

/// The smallest even size of the video's shape that covers the frame.
fn cover(shown_w: u32, shown_h: u32, frame_w: u32, frame_h: u32) -> (u32, u32) {
    let (w, h) = (u64::from(shown_w.max(1)), u64::from(shown_h.max(1)));
    let (fw, fh) = (u64::from(frame_w), u64::from(frame_h));
    let even_up = |n: u64| (n + n % 2) as u32;
    if fw * h >= fh * w {
        // The frame is wider than the video: match widths, the height overflows.
        (even_up(fw), even_up((h * fw).div_ceil(w)))
    } else {
        (even_up((w * fh).div_ceil(h)), even_up(fh))
    }
}

impl Decoding {
    /// Which frame of this stream shows time `at`, if the stream can give it.
    fn index_of(&self, at: Flicks) -> Option<u64> {
        let ahead = at.0 - self.origin.0;
        if ahead < 0 || ahead % self.frame_length.0 != 0 {
            return None;
        }
        let index = (ahead / self.frame_length.0) as u64;
        let oldest = self.kept.keys().next().copied().unwrap_or(self.next);
        (index >= oldest && index < self.next + REACH).then_some(index)
    }

    fn frame(&mut self, index: u64) -> Result<Arc<Picture>, String> {
        loop {
            if let Some(found) = self.kept.get(&index) {
                return Ok(found.clone());
            }
            if let Some(last) = &self.ended {
                return Ok(last.clone());
            }
            let mut rgba = Vec::new();
            let more = self
                .video
                .next_frame(&mut rgba)
                .map_err(|e| e.to_string())?;
            if !more {
                // A clip may run to the very end of its file, where the last
                // frame is held for the sliver of time after it.
                let last = self
                    .kept
                    .values()
                    .next_back()
                    .cloned()
                    .ok_or("the video has no frame at that time")?;
                self.ended = Some(last);
                continue;
            }
            self.kept.insert(
                self.next,
                Arc::new(Picture {
                    width: self.width,
                    height: self.height,
                    rgba,
                }),
            );
            self.next += 1;
            while self.kept.len() > KEPT {
                self.kept.pop_first();
            }
        }
    }
}

impl FootageSource for FootageFrames {
    fn frame(
        &self,
        asset: &AssetHash,
        at: Flicks,
        fps: Fps,
        size: FrameSize,
    ) -> Result<Arc<Picture>, RenderError> {
        let unavailable = |why: String| RenderError::PictureUnavailable(asset.clone(), why);
        let mut streams = self.streams.lock().unwrap_or_else(|p| p.into_inner());
        let key = (asset.clone(), size);
        let index = match streams.get(&key).and_then(|d| d.index_of(at)) {
            Some(index) => index,
            None => {
                // One helper per video and size at a time; an old one is stopped here.
                streams.retain(|(held, _), _| held != asset);
                let decoding = self.start(asset, at, fps, size).map_err(unavailable)?;
                streams.insert(key.clone(), decoding);
                0
            }
        };
        streams
            .get_mut(&key)
            .expect("found or started above")
            .frame(index)
            .map_err(unavailable)
    }
}

#[cfg(test)]
mod tests {
    use super::cover;

    #[test]
    fn the_decoded_size_keeps_the_videos_shape_and_covers_the_frame() {
        // Same shape: exactly the frame.
        assert_eq!(cover(3840, 2160, 1920, 1080), (1920, 1080));
        assert_eq!(cover(160, 90, 640, 360), (640, 360));
        // A wide video in an upright frame: as tall as the frame, wider than it.
        assert_eq!(cover(1920, 1080, 1080, 1920), (3414, 1920));
        // An upright video in a wide frame: as wide as the frame, taller than it.
        assert_eq!(cover(1080, 1920, 640, 360), (640, 1138));
        for (w, h, fw, fh) in [(641, 359, 1920, 1080), (90, 160, 360, 640), (7, 3, 2, 2)] {
            let (cw, ch) = cover(w, h, fw, fh);
            assert!(cw >= fw && ch >= fh && cw % 2 == 0 && ch % 2 == 0);
        }
    }
}
