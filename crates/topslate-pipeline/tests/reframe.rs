//! D8: a wide video in a 9:16 project is shown through a window that follows the subject.
//!
//! The test videos are made here: a white square on grey, moving or still, 320×180.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;

use topslate_core::Flicks;
use topslate_core::reframe::ReframeKey;
use topslate_export::Cancel;
use topslate_jobs::{Caps, MemoryLedger, TokioPause};
use topslate_media::Ffmpeg;
use topslate_pipeline::{Engine, RunnerParts, import_footage};
use topslate_providers::fake;
use topslate_secrets::Redactor;
use topslate_spec::{FootageSpec, ReframeSpec, VideoSpec};
use topslate_store::ProjectStore;

const PROTO: &str = include_str!("../../topslate-spec/tests/fixtures/prototype.video.spec.md");
const SECONDS: u32 = 8;
const FPS: u32 = 24;

fn ffmpeg() -> Ffmpeg {
    Ffmpeg::locate().unwrap_or_else(|e| panic!("{e}. Build it with: bash tools/ffmpeg/build.sh"))
}

fn roomy(_: &Path) -> std::io::Result<u64> {
    Ok(u64::MAX / 2)
}

/// Eight seconds of a 40-pixel white square on grey; its left edge goes from `from` to `to`.
fn square_video(ff: &Ffmpeg, out: &Path, from: usize, to: usize) {
    let (width, height) = (320_usize, 180_usize);
    let frames = (SECONDS * FPS) as usize;
    let sound = out.with_extension("f32");
    let hum: Vec<u8> = (0..SECONDS as usize * 48_000)
        .flat_map(|n| {
            ((n as f32 * 220.0 * std::f32::consts::TAU / 48_000.0).sin() * 0.1).to_le_bytes()
        })
        .collect();
    fs::write(&sound, hum).unwrap();
    let mut encoder = ff
        .command()
        .args(["-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", "320x180"])
        .args(["-framerate", &FPS.to_string(), "-i", "pipe:0"])
        .args(["-f", "f32le", "-ar", "48000", "-ac", "1", "-i"])
        .arg(&sound)
        .args([
            "-vf",
            "format=yuv420p",
            "-c:v",
            "h264_videotoolbox",
            "-b:v",
            "1500k",
        ])
        .args(["-c:a", "aac_at", "-f", "mp4"])
        .arg(out)
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = encoder.stdin.take().unwrap();
    for n in 0..frames {
        let left =
            (from as i64 + (to as i64 - from as i64) * n as i64 / (frames as i64 - 1)) as usize;
        let mut frame = vec![90_u8; width * height * 4];
        for y in 70..110 {
            for x in left..left + 40 {
                let at = (y * width + x) * 4;
                frame[at..at + 3].fill(240);
            }
        }
        stdin.write_all(&frame).unwrap();
    }
    drop(stdin);
    let done = encoder.wait_with_output().unwrap();
    assert!(
        done.status.success(),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );
}

struct Made {
    _tmp: tempfile::TempDir,
    dir: PathBuf,
}

/// A 9:16 project whose only scene is the whole square video, with these keyframes if any.
fn project(from: usize, to: usize, keys: &[(f64, f64)]) -> Made {
    let ff = ffmpeg();
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("p.topslate");
    let mut spec = VideoSpec::parse(PROTO).unwrap();
    spec.front.scenes.truncate(1);
    spec.front.render.fps = FPS;
    spec.front.render.primary_aspect_ratio = "9:16".to_string();
    let mut store = ProjectStore::create(&dir, &spec).unwrap();
    let file = tmp.path().join("square.mp4");
    square_video(&ff, &file, from, to);
    import_footage(&mut store, &ff, &file, &roomy).unwrap();
    drop(store);
    spec.front.schema_version = "1.1.0".to_string();
    let scene = &mut spec.front.scenes[0];
    scene.narration = String::new();
    scene.data_callout = None;
    scene.duration_sec = f64::from(SECONDS);
    scene.footage = Some(FootageSpec {
        file: "square.mp4".to_string(),
        in_sec: 0.0,
        out_sec: f64::from(SECONDS),
        reframe: keys
            .iter()
            .map(|(at, x)| ReframeSpec { at: *at, x: *x })
            .collect(),
    });
    fs::write(dir.join("video.spec.md"), spec.to_markdown()).unwrap();
    Made { _tmp: tmp, dir }
}

fn engine(made: &Made) -> Engine {
    let ff = ffmpeg();
    Engine::open(
        &made.dir,
        fake::providers(&ff),
        ff,
        topslate_data::load().unwrap(),
        RunnerParts {
            caps: Caps::default(),
            ledger: Arc::new(MemoryLedger::default()),
            pause: Arc::new(TokioPause),
            redactor: Redactor::default(),
        },
    )
    .unwrap()
}

/// The path of the scene's window for a 9:16 frame, and the frames of the vertical render (90×160).
async fn path_and_frames(made: &Made) -> (Vec<ReframeKey>, Vec<Vec<u8>>) {
    let e = engine(made);
    let mut reports = e
        .render(&["draft-360-vertical".to_string()], &Cancel::new())
        .await
        .unwrap();
    let report = reports.remove(0);
    assert!(report.passed(), "{:#?}", report.checks);
    let path = e
        .crop_paths((9, 16))
        .unwrap()
        .remove("scene_01")
        .unwrap_or_default();
    let ff = ffmpeg();
    let mut stream = ff
        .decode_video(&report.video, Flicks::ZERO, FPS, 90, 160)
        .unwrap();
    let mut frames = Vec::new();
    let mut frame = Vec::new();
    while stream.next_frame(&mut frame).unwrap() {
        frames.push(frame.clone());
    }
    assert_eq!(frames.len(), (SECONDS * FPS) as usize);
    (path, frames)
}

/// How much of a frame is the white square, and whether its corners are picture (grey), not the
/// empty background a window outside the picture would show.
fn white_pixels(frame: &[u8]) -> usize {
    frame
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[0] > 190 && p[1] > 190 && p[2] > 190)
        .count()
}

fn corners_are_picture(frame: &[u8]) -> bool {
    [(1, 1), (88, 1), (1, 158), (88, 158)]
        .into_iter()
        .all(|(x, y)| {
            let at = (y * 90 + x) * 4;
            let (r, g, b) = (
                i32::from(frame[at]),
                i32::from(frame[at + 1]),
                i32::from(frame[at + 2]),
            );
            (r - b).abs() < 10 && (r - g).abs() < 10 && r > 60
        })
}

#[tokio::test]
async fn a_square_that_moves_left_to_right_is_followed_with_no_step_over_the_speed_limit() {
    let made = project(20, 260, &[]);
    let (path, frames) = path_and_frames(&made).await;
    assert!(path.len() > 20, "{path:?}");
    let rules = topslate_data::load().unwrap().footage.reframe;
    for pair in path.windows(2) {
        let seconds =
            (pair[1].at.0 - pair[0].at.0) as f64 / topslate_core::FLICKS_PER_SECOND as f64;
        let most = f64::from(rules.rules.speed_per_second) * seconds + 1.0;
        assert!(f64::from(pair[0].x.abs_diff(pair[1].x)) <= most, "{pair:?}");
    }
    // It starts over the square on the left and ends over it on the right.
    assert!(path[0].x < 300, "{path:?}");
    assert!(path.last().unwrap().x > 650, "{path:?}");
    // The whole square is in the window in every frame (40 px of 320 is 14 of the 90 across).
    for (n, frame) in frames.iter().enumerate() {
        assert!(
            white_pixels(frame) > 120,
            "frame {n} shows {} white pixels",
            white_pixels(frame)
        );
        assert!(corners_are_picture(frame), "frame {n}");
    }
}

#[tokio::test]
async fn a_still_picture_gives_a_still_window_over_its_subject() {
    let made = project(230, 230, &[]);
    let (path, frames) = path_and_frames(&made).await;
    assert!(path.iter().all(|k| k.x == path[0].x), "{path:?}");
    // The square is at 72% to 84% of the width: the window sits to the right, over it.
    assert!(path[0].x > 600, "{path:?}");
    assert!(frames.iter().all(|f| white_pixels(f) > 120));
}

#[tokio::test]
async fn keyframes_in_the_spec_win_over_the_estimate_and_the_window_never_leaves_the_frame() {
    // The square is on the right; the person pins the window to the far left, off the edge.
    let made = project(230, 230, &[(0.0, 0.0), (8.0, 0.0)]);
    let (path, frames) = path_and_frames(&made).await;
    assert_eq!(path.iter().map(|k| k.x).collect::<Vec<_>>(), [0, 0]);
    for (n, frame) in frames.iter().enumerate() {
        assert_eq!(
            white_pixels(frame),
            0,
            "frame {n}: the square is not in a window on the left"
        );
        assert!(
            corners_are_picture(frame),
            "frame {n}: the window left the picture"
        );
    }
    // Pinned from the left edge to the right edge: it slides across, always inside.
    let made = project(230, 230, &[(0.0, 0.0), (8.0, 1.0)]);
    let (_, frames) = path_and_frames(&made).await;
    assert!(frames.iter().all(|f| corners_are_picture(f)));
    assert_eq!(white_pixels(&frames[0]), 0);
    assert!(white_pixels(frames.last().unwrap()) > 120);
}
