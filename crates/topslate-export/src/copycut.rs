//! Cutting footage without drawing it again.
//!
//! A clip's picture is copied from the video as it is, from one key frame to the clip's end. Only
//! the few frames from the clip's start up to the first key frame are drawn again, because a
//! picture cannot start between key frames. The two parts are joined without encoding.
//!
//! This is done only when the whole export can be: every scene is footage from one video file
//! that already has the size, frame rate and codec of the export, and no caption is drawn on it.
//! Otherwise [`plan`] says why not, and the export draws as it always does.

use std::fs;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use topslate_core::AssetHash;
use topslate_media::Ffmpeg;

use crate::encode::Piece;
use crate::{ExportError, ExportRequest};

/// One scene's picture, to be made by copying.
pub(crate) struct CopyPiece {
    pub piece: Piece,
    file: PathBuf,
    /// The clip's first frame in the video.
    from: i64,
    /// Frames before the first key frame, which are drawn again.
    pub head: u64,
}

impl CopyPiece {
    pub fn copied(&self) -> u64 {
        self.piece.count - self.head
    }
}

/// A piece made by copying is named apart from one that was drawn, so neither is mistaken for the other.
fn copy_name(drawn: &Path) -> PathBuf {
    let stem = drawn.file_stem().map(|s| s.to_string_lossy().into_owned());
    let stem = stem.unwrap_or_default();
    let (preset, _) = stem.rsplit_once('-').unwrap_or((&stem, ""));
    let hex: String = Sha256::digest(format!("copy-v1 {stem}").as_bytes())
        .iter()
        .take(16)
        .map(|b| format!("{b:02x}"))
        .collect();
    drawn.with_file_name(format!("{preset}-{hex}.mp4"))
}

/// Decides whether the picture can be copied, and where each clip's first key frame is.
/// `Err` holds the reasons it cannot, one plain sentence each.
pub(crate) fn plan(
    ffmpeg: &Ffmpeg,
    request: &ExportRequest<'_>,
    files: crate::FilesOf<'_>,
    pieces: &[Piece],
) -> Result<Vec<CopyPiece>, Vec<String>> {
    let project = request.inputs.project;
    let preset = request.preset;
    let fps = project.fps;
    let scenes = &project.sequence.scenes;
    let mut reasons = Vec::new();
    for scene in scenes {
        if scene.footage.is_none() {
            reasons.push(format!(
                "scene {} is made, not footage, so its picture has to be drawn.",
                scene.id
            ));
        }
        if request
            .inputs
            .cues
            .get(&scene.id)
            .is_some_and(|c| !c.is_empty())
        {
            reasons.push(format!(
                "captions are burned into the picture of scene {}, so it has to be drawn again (the caption files are written either way).",
                scene.id
            ));
        }
    }
    let mut assets: Vec<&AssetHash> = scenes
        .iter()
        .filter_map(|s| s.footage.as_ref().map(|f| &f.asset))
        .collect();
    assets.dedup();
    assets.sort();
    assets.dedup();
    if assets.len() > 1 {
        reasons.push(
            "the clips come from more than one video file, and pieces of different files cannot be joined without drawing them again.".to_string(),
        );
    }
    if scenes.len() != pieces.len() {
        reasons.push("the scenes and the pieces of picture do not line up.".to_string());
    }
    if !reasons.is_empty() {
        return Err(reasons);
    }
    let Some(asset) = assets.first() else {
        return Err(vec!["there is nothing to copy.".to_string()]);
    };
    let Some(file) = files(asset) else {
        return Err(vec![
            "the video file is missing from the project.".to_string(),
        ]);
    };
    let probe = ffmpeg
        .probe(&file)
        .map_err(|e| vec![format!("the video could not be read: {e}.")])?;
    let details = probe.video.as_ref();
    if probe.codec != "h264" {
        reasons.push(format!(
            "the video is {}, not h264, the export's codec.",
            probe.codec
        ));
    }
    let (w, h) = probe.display_size().unwrap_or((0, 0));
    if (w, h) != (preset.width, preset.height) {
        reasons.push(format!(
            "the video is {w}×{h} and the export is {}×{}, so the picture has to be resized.",
            preset.width, preset.height
        ));
    }
    match details {
        Some(d)
            if d.frame_rate == (fps.as_i64() as u32, 1) && !d.variable_rate && d.rotation == 0 => {}
        _ => reasons.push(format!(
            "the video does not run at a steady {} frames a second, upright, as the project does.",
            fps.as_i64()
        )),
    }
    if !reasons.is_empty() {
        return Err(reasons);
    }
    let mut out = Vec::new();
    for (scene, piece) in scenes.iter().zip(pieces) {
        let footage = scene.footage.as_ref().expect("checked above");
        let from = footage.source_in.to_frames(fps);
        let key = first_key_frame(ffmpeg, &file, from, piece.count, fps)
            .map_err(|e| vec![e])?
            .ok_or_else(|| {
                vec![format!(
                    "scene {} has no key frame inside it, so all of it has to be drawn again.",
                    scene.id
                )]
            })?;
        out.push(CopyPiece {
            piece: Piece {
                first: piece.first,
                count: piece.count,
                path: copy_name(&piece.path),
            },
            file: file.clone(),
            from,
            head: (key - from) as u64,
        });
    }
    Ok(out)
}

/// The first key frame at or after `from`, if one is inside the `count` frames from there.
fn first_key_frame(
    ffmpeg: &Ffmpeg,
    file: &Path,
    from: i64,
    count: u64,
    fps: topslate_core::Fps,
) -> Result<Option<i64>, String> {
    let rate = fps.as_i64() as f64;
    let (a, b) = (from as f64 / rate, (from + count as i64) as f64 / rate);
    let out = std::process::Command::new(ffmpeg.dir().join("ffprobe"))
        .args(["-v", "error", "-select_streams", "v:0"])
        .args(["-show_entries", "packet=pts_time,flags", "-of", "csv=p=0"])
        .arg("-read_intervals")
        .arg(format!("{a}%{b}"))
        .arg(file)
        .output()
        .map_err(|e| format!("the helper could not start: {e}."))?;
    if !out.status.success() {
        return Err(format!(
            "the key frames could not be found: {}.",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let mut keys: Vec<i64> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| {
            let (time, flags) = line.split_once(',')?;
            let seconds: f64 = time.parse().ok()?;
            flags
                .contains('K')
                .then_some((seconds * rate).round() as i64)
        })
        .filter(|&k| k >= from && k < from + count as i64)
        .collect();
    keys.sort_unstable();
    Ok(keys.first().copied())
}

/// Makes the piece at `out`: the head drawn again, the rest copied, joined.
pub(crate) fn build(
    ffmpeg: &Ffmpeg,
    request: &ExportRequest<'_>,
    piece: &CopyPiece,
    out: &Path,
    scratch: &Path,
) -> Result<(), ExportError> {
    let fps = request.inputs.project.fps;
    let rate = fps.as_i64() as f64;
    let half = 0.5 / rate;
    let key = piece.from + piece.head as i64;
    let end = piece.from + piece.piece.count as i64;
    let tail = scratch.join(format!(".{}.tail.mp4", stem(out)));
    let head = scratch.join(format!(".{}.head.mp4", stem(out)));
    let list = scratch.join(format!(".{}.list.txt", stem(out)));
    let cleanup = || {
        for f in [&tail, &head, &list] {
            let _ = fs::remove_file(f);
        }
    };
    let run = |mut command: std::process::Command| -> Result<(), ExportError> {
        let done = command
            .output()
            .map_err(|e| ExportError::Encoder(format!("the encoder could not start: {e}")))?;
        if done.status.success() {
            Ok(())
        } else {
            Err(ExportError::Encoder(
                String::from_utf8_lossy(&done.stderr)
                    .lines()
                    .last()
                    .unwrap_or("it stopped")
                    .to_string(),
            ))
        }
    };
    let made = (|| {
        let mut parts = Vec::new();
        if piece.head > 0 {
            let mut c = ffmpeg.command();
            c.args(["-y", "-ss"])
                .arg(format!("{}", piece.from as f64 / rate - half))
                .arg("-i")
                .arg(&piece.file)
                .args(["-an", "-frames:v", &piece.head.to_string()])
                .args(["-c:v", "h264_videotoolbox", "-b:v"])
                .arg(format!("{}k", request.preset.video_kbps))
                .args(["-pix_fmt", "yuv420p", "-f", "mp4"])
                .arg(&head);
            run(c)?;
            parts.push(&head);
        }
        let mut c = ffmpeg.command();
        c.args(["-y", "-ss"])
            .arg(format!("{}", key as f64 / rate + half))
            .args(["-to"])
            .arg(format!("{}", end as f64 / rate - half))
            .arg("-i")
            .arg(&piece.file)
            .args([
                "-an",
                "-c:v",
                "copy",
                "-avoid_negative_ts",
                "make_zero",
                "-f",
                "mp4",
            ])
            .arg(&tail);
        run(c)?;
        parts.push(&tail);
        let mut text = String::from("ffconcat version 1.0\n");
        for part in parts {
            let path = fs::canonicalize(part)?;
            text.push_str(&format!(
                "file '{}'\n",
                path.to_string_lossy().replace('\'', "'\\''")
            ));
        }
        fs::write(&list, text)?;
        let mut c = ffmpeg.command();
        c.args(["-y", "-f", "concat", "-safe", "0", "-i"])
            .arg(&list)
            .args(["-c", "copy", "-f", "mp4"])
            .arg(out);
        run(c)?;
        // Cut and joined, but is it what was asked for: the right number of frames, readable?
        let streams = ffmpeg.streams(out)?;
        let frames = streams
            .iter()
            .find(|s| s.kind == "video")
            .and_then(|s| s.frames);
        if frames != Some(piece.piece.count) {
            return Err(ExportError::Encoder(format!(
                "the copied piece has {frames:?} frames, not {}",
                piece.piece.count
            )));
        }
        let mut c = ffmpeg.command();
        c.arg("-i").arg(out).args(["-f", "null", "-"]);
        run(c)
    })();
    cleanup();
    if made.is_err() {
        let _ = fs::remove_file(out);
    }
    made
}

fn stem(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}
