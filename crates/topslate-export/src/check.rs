//! Checking a finished file with the helper, independently of how it was made.

use std::io::Read;
use std::path::Path;

use topslate_audio::{Loudness, Meter};
use topslate_core::{Flicks, Fps};
use topslate_data::ExportPreset;
use topslate_media::Ffmpeg;

use crate::{Check, ExportError};

pub(crate) fn check_file(
    ffmpeg: &Ffmpeg,
    file: &Path,
    preset: &ExportPreset,
    frames: u64,
    fps: Fps,
    target_lufs: i8,
    ceiling_dbtp: f64,
) -> Result<(Vec<Check>, Loudness), ExportError> {
    let streams = ffmpeg.streams(file)?;
    let video: Vec<_> = streams.iter().filter(|s| s.kind == "video").collect();
    let audio: Vec<_> = streams.iter().filter(|s| s.kind == "audio").collect();
    let mut checks = Vec::new();

    checks.push(Check {
        name: "streams",
        passed: video.len() == 1
            && audio.len() == 1
            && video[0].codec == "h264"
            && audio[0].codec == "aac",
        detail: streams
            .iter()
            .map(|s| format!("{} {}", s.kind, s.codec))
            .collect::<Vec<_>>()
            .join(", "),
    });

    let size = video.first().map(|v| (v.width, v.height));
    checks.push(Check {
        name: "picture size",
        passed: size == Some((Some(preset.width), Some(preset.height))),
        detail: match size {
            Some((Some(w), Some(h))) => {
                format!("{w}×{h}, expected {}×{}", preset.width, preset.height)
            }
            _ => "no picture size".to_string(),
        },
    });

    let one_frame = Flicks::from_frames(1, fps);
    let expected = Flicks::from_frames(frames as i64, fps);
    let length = video.first().and_then(|v| v.duration);
    let counted = video.first().and_then(|v| v.frames);
    checks.push(Check {
        name: "length",
        passed: counted == Some(frames)
            && length.is_some_and(|l| (l - expected).0.abs() <= one_frame.0),
        detail: format!(
            "{} frames ({} expected), {}",
            counted.map_or("unknown".to_string(), |n| n.to_string()),
            frames,
            length.map_or("unknown length".to_string(), |l| format!(
                "{} ms",
                l.to_millis()
            ))
        ),
    });

    // A platform's published file size limit, when the preset has one.
    if let Some(limit) = preset.max_bytes {
        let bytes = std::fs::metadata(file).map(|m| m.len()).unwrap_or(u64::MAX);
        checks.push(Check {
            name: "file size",
            passed: bytes <= limit,
            detail: format!("{bytes} bytes, limit {limit}"),
        });
    }

    let mut meter = Meter::new();
    let mut stream = ffmpeg.decode_audio(file)?;
    let mut bytes = vec![0_u8; 64 * 1024];
    let mut values = Vec::with_capacity(bytes.len() / 4);
    loop {
        let read = stream.read(&mut bytes)?;
        if read == 0 {
            break;
        }
        values.clear();
        values.extend(
            bytes[..read - read % 4]
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| f32::from_le_bytes(*b)),
        );
        meter.add(&values);
    }
    let loudness = meter.finish();
    let verdict = loudness_verdict(&loudness, target_lufs, ceiling_dbtp);
    checks.push(Check {
        name: "loudness",
        passed: verdict.passed,
        detail: format!(
            "{:.1} LUFS (target {target_lufs}), true peak {:.1} dBTP (ceiling {ceiling_dbtp:.1}){}",
            loudness.integrated_lufs,
            loudness.true_peak_dbtp,
            if verdict.held_by_peak {
                "; held below target by the peak limit"
            } else {
                ""
            }
        ),
    });
    Ok((checks, loudness))
}

/// How a measured file compares with the loudness target and the peak ceiling.
struct LoudnessVerdict {
    passed: bool,
    /// Quieter than the target only because raising it would pass the ceiling.
    held_by_peak: bool,
}

/// A file passes when its true peak is under the ceiling (the meter and the
/// limiter may differ by a tenth of a decibel) and it is within one unit of the
/// target. It may be quieter than that only if it is already at the ceiling,
/// because then the peak, not the mix, is what held it down. Too loud never passes.
fn loudness_verdict(loudness: &Loudness, target_lufs: i8, ceiling_dbtp: f64) -> LoudnessVerdict {
    let difference = loudness.integrated_lufs - f64::from(target_lufs);
    let under_ceiling = loudness.true_peak_dbtp <= ceiling_dbtp + 0.1;
    let on_target = difference.abs() <= 1.0;
    let held_by_peak = difference < -1.0 && loudness.true_peak_dbtp >= ceiling_dbtp - 0.5;
    LoudnessVerdict {
        passed: under_ceiling && (on_target || held_by_peak),
        held_by_peak,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measured(lufs: f64, peak: f64) -> Loudness {
        Loudness {
            integrated_lufs: lufs,
            true_peak_dbtp: peak,
            range_lu: 5.0,
        }
    }

    #[test]
    fn on_target_with_the_peak_under_the_ceiling_passes() {
        assert!(loudness_verdict(&measured(-14.4, -2.0), -14, -1.0).passed);
    }

    #[test]
    fn a_peak_over_the_ceiling_fails_even_when_on_target() {
        assert!(!loudness_verdict(&measured(-14.0, -0.2), -14, -1.0).passed);
    }

    #[test]
    fn quiet_passes_only_when_the_peak_is_what_held_it_down() {
        let held = loudness_verdict(&measured(-17.0, -1.1), -14, -1.0);
        assert!(held.passed && held.held_by_peak);
        // Quiet with plenty of room under the ceiling is a bad mix, not a limited one.
        assert!(!loudness_verdict(&measured(-17.0, -6.0), -14, -1.0).passed);
    }

    #[test]
    fn too_loud_never_passes_even_at_the_ceiling() {
        assert!(!loudness_verdict(&measured(-9.0, -1.0), -14, -1.0).passed);
    }
}
