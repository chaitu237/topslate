//! The helper itself: finding it, checking it, and asking it for things.

use std::env;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Duration;

use topslate_core::Flicks;

use crate::process::{last_line, run};
use crate::sniff::{Sniffed, sniff};
use crate::{Limits, MediaError, MediaKind, Picture, Probe, StreamInfo, VideoDetails};

/// The helper programs, checked and ready.
#[derive(Clone, Debug)]
pub struct Ffmpeg {
    dir: PathBuf,
    ffmpeg: PathBuf,
    ffprobe: PathBuf,
    limits: Limits,
}

impl Ffmpeg {
    /// Finds the helper: the folder named by `TOPSLATE_FFMPEG_DIR`, else the
    /// folder the program itself is in, else (development builds only) the
    /// folder the build recipe writes to. The search path is never used, so
    /// whatever FFmpeg happens to be installed is never picked up by accident.
    pub fn locate() -> Result<Ffmpeg, MediaError> {
        let mut places = Vec::new();
        if let Some(dir) = env::var_os("TOPSLATE_FFMPEG_DIR") {
            places.push(PathBuf::from(dir));
        }
        if let Some(dir) = env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(Path::to_path_buf))
        {
            places.push(dir);
        }
        if cfg!(debug_assertions) {
            places.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/ffmpeg/out/bin"));
        }
        match places.iter().find(|dir| dir.join("ffmpeg").is_file()) {
            Some(dir) => Ffmpeg::at(dir, Limits::default()),
            None => Err(MediaError::HelperMissing(format!(
                "looked in {}",
                places
                    .iter()
                    .map(|p| p.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ))),
        }
    }

    /// Uses the helper in `dir`, after checking that it runs and that it was
    /// built without the parts that may not be shipped in a sold product.
    pub fn at(dir: &Path, limits: Limits) -> Result<Ffmpeg, MediaError> {
        let ffmpeg = dir.join("ffmpeg");
        let ffprobe = dir.join("ffprobe");
        for program in [&ffmpeg, &ffprobe] {
            if !program.is_file() {
                return Err(MediaError::HelperMissing(format!(
                    "{} does not exist",
                    program.display()
                )));
            }
        }
        let mut command = Command::new(&ffmpeg);
        command.args(["-hide_banner", "-buildconf"]);
        let finished = run(command, limits.probe, "checking the helper", 1 << 20)?;
        let configuration = String::from_utf8_lossy(&finished.stdout);
        for flag in ["--enable-gpl", "--enable-nonfree"] {
            if configuration.split_whitespace().any(|word| word == flag) {
                return Err(MediaError::HelperNotShippable(format!(
                    "{} was built with {flag}",
                    ffmpeg.display()
                )));
            }
        }
        if !finished.status.success() {
            return Err(MediaError::Failed(last_line(&finished.stderr)));
        }
        Ok(Ffmpeg {
            dir: dir.to_path_buf(),
            ffmpeg,
            ffprobe,
            limits,
        })
    }

    /// The folder the helper programs are in.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn limits(&self) -> &Limits {
        &self.limits
    }

    /// A bare FFmpeg command for callers that drive an encode themselves.
    pub fn command(&self) -> Command {
        let mut command = Command::new(&self.ffmpeg);
        command.args(["-hide_banner", "-v", "error"]);
        command
    }

    /// Reads what a file is, after checking its size and its first bytes. A
    /// picture is also decoded once, so a file that is cut short is caught
    /// here and not in the middle of a render.
    pub fn probe(&self, file: &Path) -> Result<Probe, MediaError> {
        let (sniffed, probe) = self.describe(file)?;
        if sniffed.is_still() {
            let mut command = self.command();
            command
                .args(["-xerror", "-f", sniffed.reader(), "-i"])
                .arg(file)
                .args(["-frames:v", "1", "-f", "null", "-"]);
            let finished = run(command, self.limits.still, "checking a picture", 1 << 20)?;
            if !finished.status.success() || !finished.stderr.trim().is_empty() {
                return Err(MediaError::NotMedia(format!(
                    "the picture is damaged ({})",
                    last_line(&finished.stderr)
                )));
            }
        }
        Ok(probe)
    }

    fn describe(&self, file: &Path) -> Result<(Sniffed, Probe), MediaError> {
        let size = fs::metadata(file)?.len();
        if size > self.limits.max_file_bytes {
            return Err(MediaError::TooLarge(format!(
                "the file is {size} bytes; the limit is {}",
                self.limits.max_file_bytes
            )));
        }
        let sniffed = sniff(file)?;

        let mut command = Command::new(&self.ffprobe);
        command
            .args(["-v", "error", "-f", sniffed.reader()])
            .args([
                "-show_entries",
                "stream=codec_type,codec_name,width,height,channels,sample_rate,duration,r_frame_rate,avg_frame_rate:stream_side_data=rotation:format=duration:format_tags=major_brand",
                "-of",
                "json",
            ])
            .arg(file);
        let finished = run(
            command,
            self.limits.probe,
            "reading a file's description",
            1 << 20,
        )?;
        if !finished.status.success() {
            return Err(MediaError::NotMedia(last_line(&finished.stderr)));
        }
        let json: serde_json::Value = serde_json::from_slice(&finished.stdout).map_err(|e| {
            MediaError::Failed(format!("the helper's answer was not understood: {e}"))
        })?;
        let streams = json["streams"].as_array().cloned().unwrap_or_default();
        let stream_of = |kind: &str| streams.iter().find(|s| s["codec_type"] == kind);
        let number = |value: &serde_json::Value| -> Option<u32> {
            value
                .as_u64()
                .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
                .and_then(|n| u32::try_from(n).ok())
                .filter(|n| *n > 0)
        };
        let duration = |stream: &serde_json::Value| {
            stream["duration"]
                .as_str()
                .or_else(|| json["format"]["duration"].as_str())
                .and_then(parse_seconds)
        };

        let video = stream_of("video");
        let audio = stream_of("audio");
        let probe = match (sniffed.is_still(), video, audio) {
            (true, Some(video), _) | (false, Some(video), _) => {
                let (Some(width), Some(height)) =
                    (number(&video["width"]), number(&video["height"]))
                else {
                    return Err(MediaError::NotMedia("the picture has no size".to_string()));
                };
                if u64::from(width) * u64::from(height) > self.limits.max_pixels {
                    return Err(MediaError::TooLarge(format!(
                        "the picture is {width}×{height}; the limit is {} pixels",
                        self.limits.max_pixels
                    )));
                }
                Probe {
                    kind: if sniffed.is_still() {
                        MediaKind::Still
                    } else {
                        MediaKind::Video
                    },
                    codec: text(&video["codec_name"]),
                    width: Some(width),
                    height: Some(height),
                    duration: if sniffed.is_still() {
                        None
                    } else {
                        duration(video)
                    },
                    channels: audio.and_then(|a| number(&a["channels"])),
                    sample_rate: audio.and_then(|a| number(&a["sample_rate"])),
                    video: (!sniffed.is_still()).then(|| VideoDetails {
                        container: container(&json["format"]["tags"]["major_brand"]),
                        frame_rate: fraction(&video["r_frame_rate"]).unwrap_or((0, 1)),
                        variable_rate: variable_rate(
                            fraction(&video["r_frame_rate"]),
                            fraction(&video["avg_frame_rate"]),
                        ),
                        rotation: rotation(video),
                        audio_tracks: streams
                            .iter()
                            .filter(|s| s["codec_type"] == "audio")
                            .count() as u32,
                    }),
                }
            }
            (false, None, Some(audio)) => {
                let Some(sample_rate) = number(&audio["sample_rate"]) else {
                    return Err(MediaError::NotMedia(
                        "the sound has no sample rate".to_string(),
                    ));
                };
                Probe {
                    kind: MediaKind::Audio,
                    codec: text(&audio["codec_name"]),
                    width: None,
                    height: None,
                    duration: duration(audio),
                    channels: number(&audio["channels"]),
                    sample_rate: Some(sample_rate),
                    video: None,
                }
            }
            _ => {
                return Err(MediaError::NotMedia(
                    "nothing in the file can be played".to_string(),
                ));
            }
        };
        Ok((sniffed, probe))
    }

    /// Every stream in a file, for checking a finished export.
    pub fn streams(&self, file: &Path) -> Result<Vec<StreamInfo>, MediaError> {
        let sniffed = sniff(file)?;
        let mut command = Command::new(&self.ffprobe);
        command
            .args(["-v", "error", "-f", sniffed.reader(), "-count_packets"])
            .args([
                "-show_entries",
                "stream=codec_type,codec_name,width,height,duration,nb_read_packets",
                "-of",
                "json",
            ])
            .arg(file);
        let finished = run(
            command,
            self.limits.still,
            "listing a file's streams",
            1 << 20,
        )?;
        if !finished.status.success() {
            return Err(MediaError::NotMedia(last_line(&finished.stderr)));
        }
        let json: serde_json::Value = serde_json::from_slice(&finished.stdout).map_err(|e| {
            MediaError::Failed(format!("the helper's answer was not understood: {e}"))
        })?;
        let number = |v: &serde_json::Value| {
            v.as_u64()
                .or_else(|| v.as_str().and_then(|t| t.parse().ok()))
        };
        Ok(json["streams"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .map(|s| StreamInfo {
                kind: text(&s["codec_type"]),
                codec: text(&s["codec_name"]),
                width: number(&s["width"]).and_then(|n| u32::try_from(n).ok()),
                height: number(&s["height"]).and_then(|n| u32::try_from(n).ok()),
                duration: s["duration"].as_str().and_then(parse_seconds),
                frames: number(&s["nb_read_packets"]),
            })
            .collect())
    }

    /// Decodes a picture. One larger than `max_edge` on its longer side is
    /// scaled down to fit; a smaller one is left as it is.
    pub fn decode_still(&self, file: &Path, max_edge: u32) -> Result<Picture, MediaError> {
        let (sniffed, probe) = self.describe(file)?;
        let (Some(width), Some(height)) = (probe.width, probe.height) else {
            return Err(MediaError::NotMedia("it is not a picture".to_string()));
        };
        if !sniffed.is_still() {
            return Err(MediaError::NotMedia(
                "it is not a still picture".to_string(),
            ));
        }
        let (width, height) = fit_within(width, height, max_edge.max(1));
        let bytes = u64::from(width) * u64::from(height) * 4;

        let mut command = self.command();
        command
            .args(["-xerror", "-f", sniffed.reader(), "-i"])
            .arg(file)
            .args(["-frames:v", "1", "-vf"])
            .arg(format!("scale={width}:{height}:flags=bilinear"))
            .args(["-f", "rawvideo", "-pix_fmt", "rgba", "-"]);
        let finished = run(command, self.limits.still, "decoding a picture", bytes)?;
        if !finished.status.success() || finished.stdout.len() as u64 != bytes {
            return Err(MediaError::NotMedia(format!(
                "the picture could not be decoded ({})",
                last_line(&finished.stderr)
            )));
        }
        let mut rgba = finished.stdout;
        // Flatten any transparency onto black so every pixel is opaque.
        for pixel in rgba.as_chunks_mut::<4>().0 {
            let alpha = u32::from(pixel[3]);
            if alpha != 255 {
                for channel in &mut pixel[..3] {
                    *channel = ((u32::from(*channel) * alpha + 127) / 255) as u8;
                }
                pixel[3] = 255;
            }
        }
        Ok(Picture {
            width,
            height,
            rgba,
        })
    }

    /// Opens a sound file as a stream of 32-bit float samples, little-endian,
    /// 48 kHz, two channels interleaved. Nothing is held in memory beyond
    /// what the reader asks for.
    pub fn decode_audio(&self, file: &Path) -> Result<AudioStream, MediaError> {
        let (sniffed, probe) = self.describe(file)?;
        if sniffed.is_still() || probe.sample_rate.is_none() {
            return Err(MediaError::NotMedia("it has no sound".to_string()));
        }
        let mut command = self.command();
        command
            .args(["-f", sniffed.reader(), "-i"])
            .arg(file)
            .args(["-vn", "-f", "f32le", "-ar", "48000", "-ac", "2", "-"]);
        stream(command, self.limits.audio)
    }

    /// Writes the sound of `file` from `start` for `length` as a WAV file a
    /// recogniser can read: 16 kHz, one channel, 16-bit. Exact to the sample.
    pub fn extract_audio(
        &self,
        file: &Path,
        start: Flicks,
        length: Flicks,
        out: &Path,
    ) -> Result<(), MediaError> {
        let (sniffed, probe) = self.describe(file)?;
        if sniffed.is_still() || probe.sample_rate.is_none() {
            return Err(MediaError::NotMedia("it has no sound".to_string()));
        }
        let seconds = |t: Flicks| {
            let micros = (i128::from(t.0.max(0)) * 10 / 7_056) as i64;
            format!("{}.{:06}", micros / 1_000_000, micros % 1_000_000)
        };
        let mut command = self.command();
        command
            .args(["-y", "-f", sniffed.reader(), "-i"])
            .arg(file)
            // After the input, so the cut is made on decoded samples and is exact.
            .args(["-ss", &seconds(start), "-t", &seconds(length)])
            .args([
                "-vn",
                "-ac",
                "1",
                "-ar",
                "16000",
                "-c:a",
                "pcm_s16le",
                "-f",
                "wav",
            ])
            .arg(out);
        let finished = run(command, self.limits.audio, "cutting out sound", 1 << 20)?;
        if finished.status.success() {
            Ok(())
        } else {
            Err(MediaError::Failed(last_line(&finished.stderr)))
        }
    }

    /// Decodes a video's frames from `start`, one every 1/`fps` of a second,
    /// each scaled to exactly `width`×`height` and turned the way the file
    /// says it is shown. Frames come as opaque RGBA, rows from the top.
    pub fn decode_video(
        &self,
        file: &Path,
        start: Flicks,
        fps: u32,
        width: u32,
        height: u32,
    ) -> Result<VideoStream, MediaError> {
        let (sniffed, probe) = self.describe(file)?;
        if probe.video.is_none() {
            return Err(MediaError::NotMedia("it is not a video".to_string()));
        }
        if width == 0 || height == 0 || fps == 0 {
            return Err(MediaError::NotMedia(
                "a frame needs a size and a rate".to_string(),
            ));
        }
        // Exact to the microsecond; the helper then decodes from the picture before it.
        let micros = (i128::from(start.0.max(0)) * 10 / 7_056) as i64;
        let mut command = self.command();
        command
            .arg("-ss")
            .arg(format!("{}.{:06}", micros / 1_000_000, micros % 1_000_000))
            .args(["-f", sniffed.reader(), "-i"])
            .arg(file)
            .args(["-map", "0:v:0", "-an", "-vf"])
            .arg(format!("fps={fps},scale={width}:{height},format=rgba"))
            .args(["-f", "rawvideo", "-pix_fmt", "rgba", "-"]);
        Ok(VideoStream {
            bytes: stream(command, self.limits.proxy)?,
            frame_len: width as usize * height as usize * 4,
        })
    }

    /// Writes a proxy of a video: H.264 at a steady rate, fitted inside 960×540
    /// (540×960 for an upright picture), turned the way it is shown, with the
    /// first sound track as AAC. Written next to `out` and moved into place
    /// only when complete.
    pub fn make_proxy(&self, source: &Path, probe: &Probe, out: &Path) -> Result<(), MediaError> {
        let (Some((width, height)), Some(video)) = (probe.display_size(), probe.video.as_ref())
        else {
            return Err(MediaError::NotMedia("it is not a video".to_string()));
        };
        let (box_w, box_h) = if height > width {
            (540, 960)
        } else {
            (960, 540)
        };
        let (w, h) = even_fit(width, height, box_w, box_h);
        let (num, den) = match video.frame_rate {
            (n, d) if n > 0 && d > 0 && u64::from(n) <= 60 * u64::from(d) => (n, d),
            _ => (30, 1),
        };
        let partial = out.with_extension("partial");
        let mut command = self.command();
        command
            .args(["-y", "-f", "mov", "-i"])
            .arg(source)
            .args(["-map", "0:v:0", "-map", "0:a:0?", "-vf"])
            .arg(format!("scale={w}:{h},fps={num}/{den},format=yuv420p"))
            .args([
                "-c:v",
                "h264_videotoolbox",
                "-b:v",
                "2M",
                "-c:a",
                "aac_at",
                "-b:a",
                "128k",
                "-f",
                "mp4",
            ])
            .arg(&partial);
        let finished = run(command, self.limits.proxy, "making a proxy", 1 << 20);
        let result = match finished {
            Ok(done) if done.status.success() => {
                fs::rename(&partial, out).map_err(MediaError::from)
            }
            Ok(done) => Err(MediaError::Failed(last_line(&done.stderr))),
            Err(e) => Err(e),
        };
        if result.is_err() {
            let _ = fs::remove_file(&partial);
        }
        result
    }

    /// Writes a test card as a PNG. For tests and stand-in providers.
    pub fn test_picture(&self, out: &Path, width: u32, height: u32) -> Result<(), MediaError> {
        // The generator only makes even sizes; crop down to the size asked for.
        let (even_w, even_h) = (width + width % 2, height + height % 2);
        let mut command = self.command();
        command
            .args(["-y", "-f", "lavfi", "-i"])
            .arg(format!("testsrc2=size={even_w}x{even_h}:rate=1:duration=1"))
            .args(["-frames:v", "1", "-vf"])
            // Converted to plain RGB first: cropping the generator's own format
            // would round the size to even numbers.
            .arg(format!("format=rgb24,crop={width}:{height}:0:0"))
            .args(["-c:v", "png", "-f", "image2"])
            .arg(out);
        self.finish(command, "making a test picture")
    }

    /// Writes a sine tone as a 48 kHz mono WAV file. For tests and stand-in providers.
    pub fn test_tone(&self, out: &Path, length: Flicks, hz: u32) -> Result<(), MediaError> {
        let ms = length.to_millis().max(1);
        let mut command = self.command();
        command
            .args(["-y", "-f", "lavfi", "-i"])
            .arg(format!(
                "sine=frequency={hz}:sample_rate=48000:duration={}.{:03}",
                ms / 1000,
                ms % 1000
            ))
            .args(["-c:a", "pcm_s16le", "-f", "wav"])
            .arg(out);
        self.finish(command, "making a test tone")
    }

    fn finish(&self, command: Command, doing: &'static str) -> Result<(), MediaError> {
        let finished = run(command, self.limits.still, doing, 1 << 20)?;
        if finished.status.success() {
            Ok(())
        } else {
            Err(MediaError::Failed(last_line(&finished.stderr)))
        }
    }
}

/// The largest even size of the same shape as `width`×`height` that fits the box,
/// never larger than the picture itself.
fn even_fit(width: u32, height: u32, box_w: u32, box_h: u32) -> (u32, u32) {
    let (w, h) = (u64::from(width), u64::from(height));
    let (bw, bh) = (u64::from(box_w), u64::from(box_h));
    // Never made larger; otherwise scaled by whichever side is tighter.
    let (out_w, out_h) = if w <= bw && h <= bh {
        (w, h)
    } else if w * bh >= h * bw {
        (bw, (h * bw + w / 2) / w)
    } else {
        ((w * bh + h / 2) / h, bh)
    };
    (((out_w as u32) & !1).max(2), ((out_h as u32) & !1).max(2))
}

/// `qt  ` is QuickTime; every other brand is a kind of MP4.
fn container(brand: &serde_json::Value) -> String {
    match brand.as_str().map(str::trim) {
        Some("qt") => "mov".to_string(),
        _ => "mp4".to_string(),
    }
}

/// A rate such as `30000/1001`.
fn fraction(value: &serde_json::Value) -> Option<(u32, u32)> {
    let (num, den) = value.as_str()?.split_once('/')?;
    let (num, den) = (num.parse().ok()?, den.parse().ok()?);
    (num > 0 && den > 0).then_some((num, den))
}

/// The frames are unevenly spaced when the average rate is more than half a
/// percent away from the rate the file declares.
fn variable_rate(declared: Option<(u32, u32)>, average: Option<(u32, u32)>) -> bool {
    let (Some((dn, dd)), Some((an, ad))) = (declared, average) else {
        return false;
    };
    let declared = u128::from(dn) * u128::from(ad);
    let average = u128::from(an) * u128::from(dd);
    declared.abs_diff(average) * 200 > declared
}

/// Degrees the picture is turned when shown, as 0, 90, 180 or 270.
fn rotation(stream: &serde_json::Value) -> u32 {
    let degrees = stream["side_data_list"]
        .as_array()
        .into_iter()
        .flatten()
        .find_map(|side| side["rotation"].as_i64())
        .unwrap_or(0);
    let turned = degrees.rem_euclid(360);
    // Rounded to the nearest quarter turn.
    (((turned + 45) / 90 % 4) * 90) as u32
}

fn text(value: &serde_json::Value) -> String {
    value.as_str().unwrap_or("unknown").to_string()
}

/// Shrinks a size to fit `max_edge` on its longer side, keeping its shape.
fn fit_within(width: u32, height: u32, max_edge: u32) -> (u32, u32) {
    let longer = width.max(height);
    if longer <= max_edge {
        return (width, height);
    }
    let scale = |side: u32| {
        let scaled =
            (u64::from(side) * u64::from(max_edge) + u64::from(longer) / 2) / u64::from(longer);
        (scaled as u32).max(1)
    };
    (scale(width), scale(height))
}

/// Reads a length such as `2.000000` (seconds) exactly, without floats.
fn parse_seconds(text: &str) -> Option<Flicks> {
    let (whole, fraction) = text.trim().split_once('.').unwrap_or((text.trim(), ""));
    if whole.is_empty() || !whole.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let fraction: String = fraction.chars().take(6).collect();
    if !fraction.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let micros: i64 = whole
        .parse::<i64>()
        .ok()?
        .checked_mul(1_000_000)?
        .checked_add(format!("{fraction:0<6}").parse().ok()?)?;
    // 705,600,000 flicks per second is 705.6 per microsecond.
    Some(Flicks(micros.checked_mul(7_056)? / 10))
}

/// Starts the helper and hands back what it writes, stopped when `limit` is up.
fn stream(mut command: Command, limit: Duration) -> Result<AudioStream, MediaError> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = command
        .spawn()
        .map_err(|e| MediaError::HelperMissing(e.to_string()))?;
    let stdout = child.stdout.take().expect("stdout was piped");
    let child = Arc::new(Mutex::new(child));
    let timed_out = Arc::new(AtomicBool::new(false));
    // A read can block for as long as the helper says nothing, so the limit cannot be
    // checked from the reading side alone: a watchdog stops the helper when time is up.
    // Dropping the stream drops `release`, which tells the watchdog to go away.
    let (release, released) = mpsc::channel::<()>();
    let watched = (child.clone(), timed_out.clone());
    thread::spawn(move || {
        if let Err(mpsc::RecvTimeoutError::Timeout) = released.recv_timeout(limit) {
            watched.1.store(true, Ordering::SeqCst);
            let _ = watched.0.lock().unwrap_or_else(|p| p.into_inner()).kill();
        }
    });
    Ok(AudioStream {
        child,
        stdout,
        timed_out,
        _release: release,
        finished: false,
    })
}

/// A video being decoded frame by frame. Dropping it stops the helper.
pub struct VideoStream {
    bytes: AudioStream,
    frame_len: usize,
}

impl VideoStream {
    /// Reads the next frame into `into` (resized to one frame). `false` means
    /// the video has ended; `into` then holds nothing useful.
    pub fn next_frame(&mut self, into: &mut Vec<u8>) -> io::Result<bool> {
        into.resize(self.frame_len, 0);
        let mut filled = 0;
        while filled < self.frame_len {
            match self.bytes.read(&mut into[filled..]) {
                Ok(0) => return Ok(false),
                Ok(n) => filled += n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        Ok(true)
    }
}

/// Sound (or, inside a [`VideoStream`], pictures) being decoded. Dropping it stops the helper.
pub struct AudioStream {
    child: Arc<Mutex<Child>>,
    stdout: ChildStdout,
    timed_out: Arc<AtomicBool>,
    _release: mpsc::Sender<()>,
    finished: bool,
}

impl Read for AudioStream {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.finished {
            return Ok(0);
        }
        let too_long = || {
            io::Error::new(
                io::ErrorKind::TimedOut,
                "the media helper took too long while decoding",
            )
        };
        if self.timed_out.load(Ordering::SeqCst) {
            return Err(too_long());
        }
        let read = self.stdout.read(buffer)?;
        if read == 0 {
            self.finished = true;
            // Stopping the helper also ends its output, so an end of data may mean time ran out.
            if self.timed_out.load(Ordering::SeqCst) {
                return Err(too_long());
            }
            // Poll rather than block in `wait`, so the watchdog can still reach the helper.
            let status = loop {
                let exited = self
                    .child
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .try_wait()?;
                if let Some(status) = exited {
                    break status;
                }
                if self.timed_out.load(Ordering::SeqCst) {
                    return Err(too_long());
                }
                thread::sleep(Duration::from_millis(5));
            };
            if self.timed_out.load(Ordering::SeqCst) {
                return Err(too_long());
            }
            if !status.success() {
                return Err(io::Error::other(
                    "the media helper could not decode the file",
                ));
            }
        }
        Ok(read)
    }
}

impl Drop for AudioStream {
    fn drop(&mut self) {
        let mut child = self.child.lock().unwrap_or_else(|p| p.into_inner());
        let _ = child.kill();
        let _ = child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_shrink_to_fit_and_never_grow() {
        assert_eq!(fit_within(2000, 1000, 1000), (1000, 500));
        assert_eq!(fit_within(1000, 2000, 1000), (500, 1000));
        assert_eq!(fit_within(100, 50, 1000), (100, 50));
        assert_eq!(fit_within(5000, 1, 100), (100, 1));
        assert_eq!(fit_within(641, 359, 640), (640, 358));
    }

    #[test]
    fn lengths_are_read_exactly() {
        assert_eq!(parse_seconds("2.000000"), Some(Flicks::from_millis(2_000)));
        assert_eq!(parse_seconds("0.5"), Some(Flicks::from_millis(500)));
        assert_eq!(parse_seconds("10"), Some(Flicks::from_millis(10_000)));
        assert_eq!(parse_seconds("1.0000005"), Some(Flicks::from_millis(1_000)));
        assert_eq!(parse_seconds("N/A"), None);
        assert_eq!(parse_seconds("-1.0"), None);
        assert_eq!(parse_seconds(""), None);
    }
}
