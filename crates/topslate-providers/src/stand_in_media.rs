//! The placeholders for the slow kinds of making: each job is a small file in a folder, so a job
//! started by one program can be checked and collected by the next. They make real files with the
//! project's own media helper and send nothing anywhere.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use topslate_core::{Aspect, Micros};
use topslate_data::catalog::Capability;
use topslate_media::{Ffmpeg, Picture};

use crate::{CallRecord, Estimate, MediaMaker, MediaRequest, Poll, ProviderError};

/// The free placeholders for video, image edit, lip sync and upscale.
pub struct StandInMedia {
    ffmpeg: Ffmpeg,
    dir: PathBuf,
    /// How many checks a job takes before it is ready.
    checks: u32,
    fail: bool,
    price: Micros,
}

#[derive(Serialize, Deserialize)]
struct Job {
    request: MediaRequest,
    checks: u32,
}

fn bad(why: impl Into<String>) -> ProviderError {
    ProviderError::BadResponse(why.into())
}

impl StandInMedia {
    /// Placeholders that keep their jobs in `dir` and are ready after `checks` checks.
    pub fn new(ffmpeg: Ffmpeg, dir: PathBuf, checks: u32) -> StandInMedia {
        StandInMedia {
            ffmpeg,
            dir,
            checks: checks.max(1),
            fail: false,
            price: Micros::ZERO,
        }
    }

    /// Placeholders whose jobs fail when they would have been ready.
    pub fn failing(mut self) -> StandInMedia {
        self.fail = true;
        self
    }

    /// Placeholders that report `price` for each job (still calling nothing), to try the limits.
    pub fn priced(mut self, price: Micros) -> StandInMedia {
        self.price = price;
        self
    }

    fn file(&self, remote: &str) -> Result<PathBuf, ProviderError> {
        // The id is ours; anything else is refused rather than read as a path.
        if !remote.starts_with("standin-") || !remote[8..].chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(ProviderError::BadRequest(format!(
                "`{remote}` is not a placeholder job"
            )));
        }
        Ok(self.dir.join(format!("{remote}.json")))
    }

    fn read(&self, remote: &str) -> Result<Job, ProviderError> {
        let text = fs::read_to_string(self.file(remote)?).map_err(|_| {
            ProviderError::BadRequest(format!("there is no placeholder job `{remote}`"))
        })?;
        serde_json::from_str(&text).map_err(|e| bad(e.to_string()))
    }

    fn write(&self, remote: &str, job: &Job) -> Result<(), ProviderError> {
        fs::create_dir_all(&self.dir).map_err(|e| bad(e.to_string()))?;
        let text = serde_json::to_string(job).map_err(|e| bad(e.to_string()))?;
        fs::write(self.file(remote)?, text).map_err(|e| bad(e.to_string()))
    }

    /// What the job `remote` was asked for: what reached the placeholder.
    pub fn received(&self, remote: &str) -> Option<MediaRequest> {
        self.read(remote).ok().map(|j| j.request)
    }

    fn run(&self, mut command: Command, doing: &str) -> Result<(), ProviderError> {
        let out = command.output().map_err(|e| bad(format!("{doing}: {e}")))?;
        if out.status.success() {
            Ok(())
        } else {
            Err(bad(format!(
                "{doing}: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            )))
        }
    }

    fn input<'a>(&self, req: &'a MediaRequest, name: &str) -> Result<&'a Path, ProviderError> {
        req.inputs
            .get(name)
            .map(PathBuf::as_path)
            .ok_or_else(|| ProviderError::BadRequest(format!("this needs a {name}")))
    }

    /// Encodes `count` frames of `w` by `h` RGBA, made by `frame(n)`, as a video at 24 a second.
    fn encode(
        &self,
        w: u32,
        h: u32,
        count: u32,
        frame: impl Fn(u32) -> Vec<u8>,
        to: &Path,
    ) -> Result<(), ProviderError> {
        let mut c = self.ffmpeg.command();
        c.args([
            "-y",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "-s",
            &format!("{w}x{h}"),
            "-r",
            "24",
        ])
        .args([
            "-i",
            "pipe:0",
            "-c:v",
            "h264_videotoolbox",
            "-b:v",
            "2M",
            "-pix_fmt",
            "yuv420p",
        ])
        .args(["-an", "-f", "mp4"])
        .arg(to)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
        let mut child = c
            .spawn()
            .map_err(|e| bad(format!("the encoder would not start: {e}")))?;
        if let Some(mut stdin) = child.stdin.take() {
            for n in 0..count {
                if stdin.write_all(&frame(n)).is_err() {
                    break;
                }
            }
        }
        let out = child
            .wait_with_output()
            .map_err(|e| bad(format!("the encoder stopped: {e}")))?;
        if out.status.success() {
            Ok(())
        } else {
            Err(bad(format!(
                "the placeholder could not make its video: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            )))
        }
    }

    /// Writes one RGBA picture as a PNG file.
    fn write_png(&self, w: u32, h: u32, rgba: &[u8], to: &Path) -> Result<(), ProviderError> {
        let mut c = self.ffmpeg.command();
        c.args([
            "-y",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "-s",
            &format!("{w}x{h}"),
        ])
        .args([
            "-i",
            "pipe:0",
            "-frames:v",
            "1",
            "-c:v",
            "png",
            "-f",
            "image2",
        ])
        .arg(to)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
        let mut child = c
            .spawn()
            .map_err(|e| bad(format!("the encoder would not start: {e}")))?;
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(rgba);
        }
        let out = child
            .wait_with_output()
            .map_err(|e| bad(format!("the encoder stopped: {e}")))?;
        if out.status.success() {
            Ok(())
        } else {
            Err(bad(format!(
                "the placeholder could not make its picture: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            )))
        }
    }

    fn still(&self, file: &Path) -> Result<Picture, ProviderError> {
        self.ffmpeg.decode_still(file, 1_280).map_err(|e| {
            ProviderError::BadRequest(format!("a picture given could not be read: {e}"))
        })
    }

    fn make(&self, req: &MediaRequest, to: &Path) -> Result<(), ProviderError> {
        let (w, h) = match req.aspect {
            Aspect::Landscape => (640, 360),
            Aspect::Vertical => (360, 640),
        };
        let seconds: u32 = req
            .choices
            .get("duration_seconds")
            .and_then(|s| s.parse().ok())
            .filter(|s| (1..=60).contains(s))
            .unwrap_or(5);
        let frames = seconds * 24;
        match req.capability {
            Capability::Video => {
                let first = req
                    .inputs
                    .get("first_frame")
                    .map(|f| self.still(f))
                    .transpose()?;
                let last = req
                    .inputs
                    .get("last_frame")
                    .map(|f| self.still(f))
                    .transpose()?;
                match (first, last) {
                    (Some(a), Some(b)) => {
                        // From the first frame to the last, fading across the whole length.
                        let (a, b) = (cover(&a, w, h, 1.0, 0.5), cover(&b, w, h, 1.0, 0.5));
                        self.encode(w, h, frames, |n| mix(&a, &b, n as f32 / frames as f32), to)
                    }
                    (Some(a), None) => {
                        // The first frame, panned slowly across.
                        self.encode(
                            w,
                            h,
                            frames,
                            |n| cover(&a, w, h, 1.25, n as f32 / frames as f32),
                            to,
                        )
                    }
                    _ => {
                        let mut c = self.ffmpeg.command();
                        c.args(["-y", "-f", "lavfi", "-i"])
                            .arg(format!("testsrc2=size={w}x{h}:rate=24:duration={seconds}"))
                            .args([
                                "-c:v",
                                "h264_videotoolbox",
                                "-b:v",
                                "2M",
                                "-pix_fmt",
                                "yuv420p",
                            ])
                            .args(["-an", "-f", "mp4"])
                            .arg(to);
                        self.run(c, "the placeholder could not make its video")
                    }
                }
            }
            Capability::ImageEdit => {
                // A warmer picture: red up, blue down.
                let p = self.still(self.input(req, "picture")?)?;
                let mut rgba = p.rgba.clone();
                for px in rgba.as_chunks_mut::<4>().0 {
                    px[0] = px[0].saturating_add(28);
                    px[2] = px[2].saturating_sub(28);
                }
                self.write_png(p.width, p.height, &rgba, to)
            }
            Capability::Upscale => {
                let mut c = self.ffmpeg.command();
                c.arg("-y");
                match (req.inputs.get("picture"), req.inputs.get("video")) {
                    (Some(p), _) => {
                        c.arg("-i").arg(p).args([
                            "-vf",
                            "scale=iw*2:ih*2:flags=lanczos",
                            "-frames:v",
                            "1",
                            "-c:v",
                            "png",
                            "-f",
                            "image2",
                        ]);
                    }
                    (None, Some(v)) => {
                        c.arg("-i").arg(v).args([
                            "-vf",
                            "scale=iw*2:ih*2:flags=lanczos",
                            "-c:v",
                            "h264_videotoolbox",
                            "-b:v",
                            "4M",
                            "-pix_fmt",
                            "yuv420p",
                            "-c:a",
                            "copy",
                            "-f",
                            "mp4",
                        ]);
                    }
                    (None, None) => {
                        return Err(ProviderError::BadRequest(
                            "an upscale needs a picture or a video".into(),
                        ));
                    }
                }
                c.arg(to);
                self.run(c, "the placeholder could not make its file")
            }
            Capability::Lipsync => {
                let mut c = self.ffmpeg.command();
                c.arg("-y")
                    .arg("-i")
                    .arg(self.input(req, "video")?)
                    .arg("-i")
                    .arg(self.input(req, "sound")?)
                    .args([
                        "-map",
                        "0:v:0",
                        "-map",
                        "1:a:0",
                        "-c:v",
                        "copy",
                        "-c:a",
                        "aac_at",
                        "-b:a",
                        "128k",
                        "-shortest",
                        "-f",
                        "mp4",
                    ])
                    .arg(to);
                self.run(c, "the placeholder could not make its file")
            }
            other => Err(ProviderError::Unsupported(format!(
                "the slow placeholders do not make {}",
                other.word()
            ))),
        }
    }
}

/// `p` cut to fill `w` by `h` (no bars), enlarged `zoom` times, the window `along` (0 to 1) of the
/// way across what is left over. Nearest pixel: these are placeholders.
fn cover(p: &Picture, w: u32, h: u32, zoom: f32, along: f32) -> Vec<u8> {
    let (pw, ph) = (p.width.max(1) as f32, p.height.max(1) as f32);
    let scale = (w as f32 / pw).max(h as f32 / ph) * zoom;
    let (sw, sh) = (pw * scale, ph * scale);
    let x0 = (sw - w as f32) * along.clamp(0.0, 1.0);
    let y0 = (sh - h as f32) / 2.0;
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        let sy = (((y as f32 + y0) / scale) as u32).min(p.height.saturating_sub(1));
        for x in 0..w {
            let sx = (((x as f32 + x0) / scale) as u32).min(p.width.saturating_sub(1));
            let i = ((sy * p.width + sx) * 4) as usize;
            out.extend_from_slice(&p.rgba[i..i + 4]);
        }
    }
    out
}

/// `a` towards `b` by `t` (0 to 1).
fn mix(a: &[u8], b: &[u8], t: f32) -> Vec<u8> {
    let t = t.clamp(0.0, 1.0);
    a.iter()
        .zip(b)
        .map(|(x, y)| (f32::from(*x) * (1.0 - t) + f32::from(*y) * t).round() as u8)
        .collect()
}

#[async_trait]
impl MediaMaker for StandInMedia {
    fn provider(&self) -> &str {
        "stand-in"
    }

    fn model(&self, capability: Capability) -> String {
        format!("stand-in-{}", capability.word().replace('_', "-"))
    }

    fn estimate(&self, _request: &MediaRequest) -> Estimate {
        Estimate {
            cost: self.price,
            seconds: 0,
        }
    }

    fn poll_every(&self) -> Duration {
        Duration::from_millis(5)
    }

    fn give_up_after(&self) -> Duration {
        Duration::from_secs(60)
    }

    async fn submit(&self, request: &MediaRequest) -> Result<String, ProviderError> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let remote = format!("standin-{nanos:x}{:x}", std::process::id());
        self.write(
            &remote,
            &Job {
                request: request.clone(),
                checks: 0,
            },
        )?;
        Ok(remote)
    }

    async fn poll(&self, remote: &str) -> Result<Poll, ProviderError> {
        let mut job = self.read(remote)?;
        job.checks += 1;
        self.write(remote, &job)?;
        Ok(if job.checks < self.checks {
            Poll::Waiting
        } else if self.fail {
            Poll::Failed("the placeholder was told to fail".into())
        } else {
            Poll::Ready
        })
    }

    async fn fetch(&self, remote: &str, to: &Path) -> Result<CallRecord, ProviderError> {
        let job = self.read(remote)?;
        if job.checks < self.checks {
            return Err(ProviderError::BadRequest(format!(
                "`{remote}` is not ready yet"
            )));
        }
        self.make(&job.request, to)?;
        Ok(CallRecord {
            provider: "stand-in".into(),
            model: self.model(job.request.capability),
            cost: self.price,
            elapsed_ms: 0,
            prompt_version: "direct.v1".into(),
        })
    }
}
