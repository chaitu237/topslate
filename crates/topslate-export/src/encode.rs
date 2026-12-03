//! The two passes and the hand-off to the encoder.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::{Condvar, Mutex};
use std::thread;
use std::time::Instant;

use sha2::{Digest, Sha256};
use topslate_audio::{Limiter, Loudness, Meter, Mixer, gain_db_for, plan};
use topslate_core::{Flicks, Severity, validate};
use topslate_media::Ffmpeg;
use topslate_render::{RenderError, Target};

use crate::check::check_file;
use crate::copycut;
use crate::pool::Pool;
use crate::subtitles::{caption_entries, srt, vtt};
use crate::yuv::rgba_to_yuv420;
use crate::{CopyReport, ExportError, ExportReport, ExportRequest};

/// Files that are deleted unless the export finishes.
struct Leftovers(Vec<PathBuf>);

impl Drop for Leftovers {
    fn drop(&mut self) {
        for path in &self.0 {
            let _ = fs::remove_file(path);
        }
    }
}

pub fn export(ffmpeg: &Ffmpeg, request: &ExportRequest<'_>) -> Result<ExportReport, ExportError> {
    let started = Instant::now();
    let project = request.inputs.project;
    let blocking: Vec<_> = validate(project)
        .into_iter()
        .filter(|p| p.severity == Severity::Blocking)
        .collect();
    if !blocking.is_empty() {
        return Err(ExportError::Blocked(blocking));
    }

    let preset = request.preset;
    let stem = format!("{}.{}", request.base_name, preset.name);
    let mix_path = request.work_dir.join(format!(".{stem}.mix.f32"));
    let partial = request.out_dir.join(format!(".{stem}.partial.mp4"));
    let mut leftovers = Leftovers(vec![mix_path.clone(), partial.clone()]);

    // Pass 1: the sound, measured.
    let measured = mix_to_file(request, &mix_path)?;
    // Encoding adds a little to the peaks, so the gain aims that much under the ceiling.
    let levels = request.levels;
    let ceiling = levels.ceiling_dbtp - f64::from(levels.encode_margin_millibel) / 100.0;
    let wanted = f64::from(request.target_lufs) - measured.integrated_lufs;
    let over = measured.true_peak_dbtp + wanted - ceiling;
    let most = f64::from(levels.limiter_most_millibel) / 100.0;
    let gain_db = if wanted.is_finite() && over > 0.0 && over <= most {
        // A few peaks stand between the mix and its target: turn those down, not everything.
        let limited_path = request.work_dir.join(format!(".{stem}.limited.f32"));
        leftovers.0.push(limited_path.clone());
        let window = (levels.limiter_window.to_millis() * i64::from(topslate_audio::RATE) / 1_000)
            .max(1) as usize;
        let limiter = Limiter::new(wanted, ceiling, window);
        let limited = limit_file(request, &mix_path, &limited_path, limiter)?;
        fs::rename(&limited_path, &mix_path)?;
        // What is left to correct is small: the limiter works on samples, the ceiling
        // is a true peak, and turning peaks down takes a little loudness away.
        gain_db_for(&limited, request.target_lufs, ceiling)
    } else {
        gain_db_for(&measured, request.target_lufs, ceiling)
    };

    // Pass 2: the pictures, one piece for each scene. A piece that an earlier export made
    // from exactly the same inputs is kept and not drawn again.
    let fps = project.fps;
    let frame_length = Flicks::from_frames(1, fps);
    let frames = (project.sequence.total_duration().0 / frame_length.0).max(0) as u64;
    fs::create_dir_all(request.segment_dir)?;
    let mut pieces = plan_pieces(request, frames, frame_length, &preset.name);
    let mut copy = request.copy_from.map(|_| CopyReport {
        copied: false,
        reasons: Vec::new(),
        reencoded_frames: 0,
        copied_frames: 0,
    });
    if let (Some(files), Some(report)) = (request.copy_from, copy.as_mut()) {
        match copycut::plan(ffmpeg, request, files, &pieces) {
            Err(reasons) => report.reasons = reasons,
            Ok(plan) => {
                let mut failed = None;
                for made in &plan {
                    if fs::metadata(&made.piece.path).is_ok_and(|m| m.len() > 0) {
                        continue;
                    }
                    let name = made.piece.path.file_name().and_then(|n| n.to_str());
                    let temporary = request
                        .segment_dir
                        .join(format!(".{}.partial", name.unwrap_or("piece")));
                    leftovers.0.push(temporary.clone());
                    match copycut::build(ffmpeg, request, made, &temporary, request.segment_dir) {
                        Ok(()) => fs::rename(&temporary, &made.piece.path)?,
                        Err(ExportError::Encoder(why)) => {
                            failed = Some(why);
                            break;
                        }
                        Err(other) => return Err(other),
                    }
                    if request.cancel.is_cancelled() {
                        return Err(ExportError::Cancelled);
                    }
                }
                match failed {
                    Some(why) => {
                        report.reasons = vec![format!(
                            "the copy could not be made exactly ({why}), so the picture was drawn."
                        )];
                    }
                    None => {
                        report.copied = true;
                        report.reencoded_frames = plan.iter().map(|c| c.head).sum();
                        report.copied_frames = plan.iter().map(|c| c.copied()).sum();
                        pieces = plan.into_iter().map(|c| c.piece).collect();
                    }
                }
            }
        }
    }
    let missing: Vec<&Piece> = pieces
        .iter()
        .filter(|p| fs::metadata(&p.path).map_or(true, |m| m.len() == 0))
        .collect();
    let to_draw: u64 = missing.iter().map(|p| p.count).sum();
    let target = Target {
        size: topslate_render::FrameSize::new(preset.width, preset.height),
        aspect: preset.aspect,
        guides: false,
    };
    let mut drawn = 0;
    for piece in &missing {
        let name = piece
            .path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("piece");
        let temporary = request.segment_dir.join(format!(".{name}.partial"));
        leftovers.0.push(temporary.clone());
        encode_piece(
            ffmpeg,
            request,
            piece,
            &temporary,
            &target,
            (drawn, to_draw),
        )?;
        fs::rename(&temporary, &piece.path)?;
        drawn += piece.count;
    }
    if to_draw == 0 {
        (request.progress)(frames, frames);
    }

    // The sound is encoded on its own and the pieces are joined to it without encoding
    // the pictures again.
    let audio_path = request.work_dir.join(format!(".{stem}.audio.mp4"));
    let list_path = request.work_dir.join(format!(".{stem}.pieces.txt"));
    leftovers.0.extend([audio_path.clone(), list_path.clone()]);
    let audio = ffmpeg
        .command()
        .args(["-y", "-f", "f32le", "-ar", "48000", "-ac", "2", "-i"])
        .arg(&mix_path)
        .arg("-af")
        .arg(format!("volume={gain_db:.2}dB"))
        .args(["-c:a", "aac_at", "-b:a"])
        .arg(format!("{}k", preset.audio_kbps))
        .args(["-f", "mp4"])
        .arg(&audio_path)
        .output()
        .map_err(|e| ExportError::Encoder(format!("the encoder could not start: {e}")))?;
    if request.cancel.is_cancelled() {
        return Err(ExportError::Cancelled);
    }
    if !audio.status.success() {
        return Err(ExportError::Encoder(last_line(&String::from_utf8_lossy(
            &audio.stderr,
        ))));
    }
    let mut list = String::from("ffconcat version 1.0\n");
    for piece in &pieces {
        let path = fs::canonicalize(&piece.path)?;
        list.push_str(&format!(
            "file '{}'\n",
            path.to_string_lossy().replace('\'', "'\\''")
        ));
    }
    write_atomic(&list_path, list.as_bytes())?;
    let joined = ffmpeg
        .command()
        .args(["-y", "-f", "concat", "-safe", "0", "-i"])
        .arg(&list_path)
        .arg("-i")
        .arg(&audio_path)
        .args(["-map", "0:v", "-map", "1:a", "-c", "copy"])
        .args(["-movflags", "+faststart", "-f", "mp4"])
        .arg(&partial)
        .output()
        .map_err(|e| ExportError::Encoder(format!("the encoder could not start: {e}")))?;
    if !joined.status.success() {
        return Err(ExportError::Encoder(last_line(&String::from_utf8_lossy(
            &joined.stderr,
        ))));
    }
    let _ = fs::remove_file(&mix_path);
    let _ = fs::remove_file(&audio_path);
    let _ = fs::remove_file(&list_path);

    let (checks, loudness) = check_file(
        ffmpeg,
        &partial,
        preset,
        frames,
        fps,
        request.target_lufs,
        request.levels.ceiling_dbtp,
    )?;

    // A file that failed its checks is kept for inspection, but never under the name of a good one.
    let video = request.out_dir.join(if checks.iter().all(|c| c.passed) {
        format!("{stem}.mp4")
    } else {
        format!("{stem}.failed-checks.mp4")
    });
    let srt_path = request.out_dir.join(format!("{stem}.srt"));
    let vtt_path = request.out_dir.join(format!("{stem}.vtt"));
    let entries = caption_entries(project, request.inputs.cues, request.max_caption_chars);
    write_atomic(&srt_path, srt(&entries).as_bytes())?;
    write_atomic(&vtt_path, vtt(&entries).as_bytes())?;
    fs::rename(&partial, &video)?;
    leftovers.0.clear();
    forget_unused_pieces(request.segment_dir, &preset.name, &pieces);

    Ok(ExportReport {
        preset: preset.name.clone(),
        video,
        srt: srt_path,
        vtt: vtt_path,
        frames,
        duration: Flicks::from_frames(frames as i64, fps),
        loudness,
        checks,
        elapsed: started.elapsed(),
        copy,
    })
}

/// One scene's frames, as the run of frames the scene covers.
pub(crate) struct Piece {
    pub first: u64,
    pub count: u64,
    pub path: PathBuf,
}

/// Names the encoder and its settings in each piece's key, so a change to either makes new pieces.
const ENCODER: &str = "h264_videotoolbox yuv420p-bt709-limited converted-here-v1";

/// Splits the video into one piece per scene. A piece's file name holds a key made from
/// everything that decides what its frames look like.
fn plan_pieces(
    request: &ExportRequest<'_>,
    frames: u64,
    frame_length: Flicks,
    preset_name: &str,
) -> Vec<Piece> {
    let project = request.inputs.project;
    let sequence = &project.sequence;
    let mut runs: Vec<(usize, Flicks, u64, u64)> = Vec::new();
    for k in 0..frames {
        let Some((index, offset)) = sequence.scene_at(Flicks(frame_length.0 * k as i64)) else {
            continue;
        };
        match runs.last_mut() {
            Some(run) if run.0 == index => run.3 += 1,
            _ => runs.push((index, offset, k, 1)),
        }
    }
    let fingerprint = request.compositor.fingerprint();
    runs.into_iter()
        .map(|(index, offset, first, count)| {
            let scene = &sequence.scenes[index];
            let key = serde_json::json!({
                "compositor": fingerprint,
                "encoder": ENCODER,
                "preset": request.preset,
                "fps": project.fps.as_i64(),
                "scene": scene,
                "cues": request.inputs.cues.get(&scene.id),
                "first_frame_offset": offset.0,
                "frames": count,
            })
            .to_string();
            let hex: String = Sha256::digest(key.as_bytes())
                .iter()
                .take(16)
                .map(|b| format!("{b:02x}"))
                .collect();
            Piece {
                first,
                count,
                path: request.segment_dir.join(format!("{preset_name}-{hex}.mp4")),
            }
        })
        .collect()
}

/// Deletes this preset's pieces that the video just made does not use, so the folder
/// does not grow with every edit.
fn forget_unused_pieces(dir: &Path, preset_name: &str, used: &[Piece]) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let ours = name
            .strip_prefix(preset_name)
            .and_then(|rest| rest.strip_prefix('-'))
            .and_then(|rest| rest.strip_suffix(".mp4"))
            .is_some_and(|key| key.len() == 32 && key.bytes().all(|b| b.is_ascii_hexdigit()));
        if ours && !used.iter().any(|p| p.path == path) {
            let _ = fs::remove_file(path);
        }
    }
}

/// Draws one piece's frames and encodes them, with no sound, to `out`.
/// `done` is (frames drawn before this piece, frames to draw in all), for progress.
fn encode_piece(
    ffmpeg: &Ffmpeg,
    request: &ExportRequest<'_>,
    piece: &Piece,
    out: &Path,
    target: &Target,
    done: (u64, u64),
) -> Result<(), ExportError> {
    let preset = request.preset;
    let fps = request.inputs.project.fps;
    let frame_length = Flicks::from_frames(1, fps);
    let mut encoder = ffmpeg
        .command()
        .args(["-y", "-f", "rawvideo", "-pix_fmt", "yuv420p", "-s"])
        .arg(format!("{}x{}", preset.width, preset.height))
        // The input is tagged as what it is, as well as the output: an output tag alone makes the
        // helper convert the picture from an assumed BT.601 to BT.709 and shifts every level.
        .args(["-colorspace", "bt709", "-color_primaries", "bt709"])
        .args(["-color_trc", "bt709", "-color_range", "tv"])
        .args(["-framerate", &fps.as_i64().to_string(), "-i", "pipe:0"])
        .args(["-an", "-c:v", "h264_videotoolbox", "-b:v"])
        .arg(format!("{}k", preset.video_kbps))
        // The frames arrive already converted (BT.709, limited range); say so in the file.
        .args(["-colorspace", "bt709", "-color_primaries", "bt709"])
        .args(["-color_trc", "bt709", "-color_range", "tv"])
        .args(["-pix_fmt", "yuv420p", "-f", "mp4"])
        .arg(out)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| ExportError::Encoder(format!("the encoder could not start: {e}")))?;
    let stderr = encoder.stderr.take().expect("stderr was piped");
    let errors = thread::spawn(move || {
        let mut text = String::new();
        let _ = stderr.take(64 * 1024).read_to_string(&mut text);
        text
    });
    let pumped = pump_frames(request, &mut encoder, piece, frame_length, target, done);
    let status = match pumped {
        Ok(()) => encoder.wait()?,
        Err(e) => {
            let _ = encoder.kill();
            let _ = encoder.wait();
            let text = errors.join().unwrap_or_default();
            return Err(match e {
                PumpError::Pipe if request.cancel.is_cancelled() => ExportError::Cancelled,
                PumpError::Pipe => ExportError::Encoder(last_line(&text)),
                PumpError::Other(e) => e,
            });
        }
    };
    let text = errors.join().unwrap_or_default();
    if request.cancel.is_cancelled() {
        return Err(ExportError::Cancelled);
    }
    if !status.success() {
        return Err(ExportError::Encoder(last_line(&text)));
    }
    Ok(())
}

fn last_line(text: &str) -> String {
    text.lines()
        .rev()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("it stopped without saying why")
        .to_string()
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), ExportError> {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let temporary = path.with_file_name(format!(".{name}.writing"));
    let written = (|| {
        let mut file = File::create(&temporary)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&temporary, path)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    Ok(written?)
}

/// Mixes the whole sound to `path` and measures it on the way.
fn mix_to_file(
    request: &ExportRequest<'_>,
    path: &Path,
) -> Result<topslate_audio::Loudness, ExportError> {
    let mix_plan = plan(request.inputs.project);
    let mut mixer = Mixer::new(&mix_plan, request.levels, request.audio)?;
    let mut meter = Meter::new();
    let mut out = BufWriter::new(File::create(path)?);
    let mut block = vec![0.0_f32; 2 * 4_800];
    let mut bytes = Vec::with_capacity(block.len() * 4);
    loop {
        if request.cancel.is_cancelled() {
            return Err(ExportError::Cancelled);
        }
        let frames = mixer.read(&mut block)?;
        if frames == 0 {
            break;
        }
        let values = &block[..frames * 2];
        meter.add(values);
        bytes.clear();
        for v in values {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        out.write_all(&bytes)?;
    }
    out.flush()?;
    Ok(meter.finish())
}

/// Runs the mix in `from` through `limiter` into `to`, and measures the result.
fn limit_file(
    request: &ExportRequest<'_>,
    from: &Path,
    to: &Path,
    mut limiter: Limiter,
) -> Result<Loudness, ExportError> {
    let mut input = File::open(from)?;
    let mut out = BufWriter::new(File::create(to)?);
    let mut meter = Meter::new();
    let mut bytes = vec![0_u8; 8 * 4_800];
    let mut values = Vec::with_capacity(bytes.len() / 4);
    let mut limited = Vec::with_capacity(bytes.len() / 4);
    let mut write = |limited: &mut Vec<f32>, meter: &mut Meter| -> Result<(), ExportError> {
        meter.add(limited);
        for v in limited.iter() {
            out.write_all(&v.to_le_bytes())?;
        }
        limited.clear();
        Ok(())
    };
    loop {
        if request.cancel.is_cancelled() {
            return Err(ExportError::Cancelled);
        }
        // Whole frames only: a read may stop anywhere.
        let mut filled = 0;
        while filled < bytes.len() {
            let read = input.read(&mut bytes[filled..])?;
            if read == 0 {
                break;
            }
            filled += read;
        }
        if filled == 0 {
            break;
        }
        values.clear();
        values.extend(
            bytes[..filled - filled % 8]
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| f32::from_le_bytes(*b)),
        );
        limiter.process(&values, &mut limited);
        write(&mut limited, &mut meter)?;
    }
    limiter.finish(&mut limited);
    write(&mut limited, &mut meter)?;
    out.flush()?;
    Ok(meter.finish())
}

enum PumpError {
    /// The encoder stopped taking frames.
    Pipe,
    Other(ExportError),
}

#[derive(Default)]
struct Queue {
    /// The next frame a worker should render.
    next: u64,
    /// Frames handed to the encoder so far.
    written: u64,
    /// Frames already in the encoder's picture format.
    ready: BTreeMap<u64, Vec<u8>>,
    failed: Option<RenderError>,
    stop: bool,
}

/// Renders frames on several threads and writes them to the encoder in
/// order. A worker may only run `window` frames ahead of the encoder, so
/// memory stays flat when the encoder is slow.
fn pump_frames(
    request: &ExportRequest<'_>,
    encoder: &mut Child,
    piece: &Piece,
    frame_length: Flicks,
    target: &Target,
    done: (u64, u64),
) -> Result<(), PumpError> {
    let frames = piece.count;
    // All cores but two, so the encoder and the rest keep running, and never more than the limit.
    let workers = thread::available_parallelism()
        .map_or(1, |n| n.get())
        .saturating_sub(2)
        .clamp(1, request.max_draw_threads.max(1));
    let window = 2 * workers as u64;
    // Buffers cycle between the workers and the encoder, so about a window's worth are ever idle.
    let (drawn, converted) = (
        Pool::new(window as usize + 2),
        Pool::new(window as usize + 2),
    );
    let queue = Mutex::new(Queue::default());
    let changed = Condvar::new();
    let lock = || queue.lock().unwrap_or_else(|p| p.into_inner());
    let mut stdin = encoder.stdin.take().expect("stdin was piped");
    // Only what the workers need crosses to their threads.
    let (compositor, inputs) = (request.compositor, &request.inputs);

    thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let index = {
                        let mut q = lock();
                        loop {
                            if q.stop || q.next >= frames {
                                return;
                            }
                            if q.next < q.written + window {
                                break;
                            }
                            q = changed.wait(q).unwrap_or_else(|p| p.into_inner());
                        }
                        q.next += 1;
                        q.next - 1
                    };
                    let at = Flicks(frame_length.0 * (piece.first + index) as i64);
                    let result =
                        compositor
                            .frame_into(inputs, at, target, drawn.take())
                            .map(|frame| {
                                let mut picture = converted.take();
                                rgba_to_yuv420(
                                    &frame.rgba,
                                    frame.size.width,
                                    frame.size.height,
                                    &mut picture,
                                );
                                drawn.put(frame.rgba);
                                picture
                            });
                    let mut q = lock();
                    match result {
                        Ok(frame) => {
                            q.ready.insert(index, frame);
                        }
                        Err(e) => {
                            q.failed.get_or_insert(e);
                            q.stop = true;
                        }
                    }
                    changed.notify_all();
                }
            });
        }

        let outcome = (|| {
            for index in 0..frames {
                let frame = {
                    let mut q = lock();
                    loop {
                        if request.cancel.is_cancelled() {
                            return Err(PumpError::Pipe);
                        }
                        if let Some(e) = q.failed.take() {
                            return Err(PumpError::Other(e.into()));
                        }
                        if let Some(frame) = q.ready.remove(&index) {
                            break frame;
                        }
                        q = changed
                            .wait_timeout(q, std::time::Duration::from_millis(50))
                            .unwrap_or_else(|p| p.into_inner())
                            .0;
                    }
                };
                let sent = stdin.write_all(&frame);
                converted.put(frame);
                if sent.is_err() {
                    return Err(PumpError::Pipe);
                }
                lock().written = index + 1;
                changed.notify_all();
                (request.progress)(done.0 + index + 1, done.1);
            }
            Ok(())
        })();
        lock().stop = true;
        changed.notify_all();
        drop(stdin);
        outcome
    })
}
