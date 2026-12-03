//! D3: footage scenes are drawn from the video's own frames, with its own sound.
//!
//! The test videos are made here: every frame carries its own number as eleven
//! black or white bars, so a rendered frame says which source frame it shows.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::SystemTime;

use topslate_core::Flicks;
use topslate_export::Cancel;
use topslate_jobs::{Caps, MemoryLedger, TokioPause};
use topslate_media::Ffmpeg;
use topslate_pipeline::{Engine, RunnerParts, import_footage};
use topslate_providers::fake;
use topslate_secrets::Redactor;
use topslate_spec::{FootageSpec, VideoSpec};
use topslate_store::ProjectStore;

const PROTO: &str = include_str!("../../topslate-spec/tests/fixtures/prototype.video.spec.md");
const BARS: usize = 11;
const SLATE: [u8; 3] = [18, 22, 31];

fn ffmpeg() -> Ffmpeg {
    Ffmpeg::locate().unwrap_or_else(|e| panic!("{e}. Build it with: bash tools/ffmpeg/build.sh"))
}

fn roomy(_: &Path) -> std::io::Result<u64> {
    Ok(u64::MAX / 2)
}

/// Writes a video of `frames` numbered frames at `fps`, `width`×`height`, with a
/// 1 kHz tone lasting 0.2 s from the start of each frame in `beeps` over a quiet
/// hum. `turned` marks it as a phone video to be shown turned by 90°.
fn numbered_video(
    ff: &Ffmpeg,
    out: &Path,
    (width, height): (usize, usize),
    fps: u32,
    frames: u32,
    beeps: &[u32],
    turned: bool,
) {
    let dir = out.parent().unwrap();
    let sound = dir.join("sound.f32");
    let samples = (u64::from(frames) * 48_000 / u64::from(fps)) as usize;
    // A quiet hum throughout, so the video has a loudness to bring to the target.
    let mut pcm: Vec<f32> = (0..samples)
        .flat_map(|n| {
            let value = (n as f32 * 220.0 * std::f32::consts::TAU / 48_000.0).sin() * 0.03;
            [value, value]
        })
        .collect();
    for beep in beeps {
        let from = (u64::from(*beep) * 48_000 / u64::from(fps)) as usize;
        for n in 0..9_600.min(samples - from) {
            let value = (n as f32 * 1_000.0 * std::f32::consts::TAU / 48_000.0).sin() * 0.5;
            pcm[(from + n) * 2] = value;
            pcm[(from + n) * 2 + 1] = value;
        }
    }
    fs::write(
        &sound,
        pcm.iter()
            .flat_map(|v| v.to_le_bytes())
            .collect::<Vec<u8>>(),
    )
    .unwrap();

    let plain = dir.join("plain.mp4");
    let mut encoder = ff
        .command()
        .args(["-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-s"])
        .arg(format!("{width}x{height}"))
        .args(["-framerate", &fps.to_string(), "-i", "pipe:0"])
        .args(["-f", "f32le", "-ar", "48000", "-ac", "2", "-i"])
        .arg(&sound)
        .args([
            "-vf",
            "format=yuv420p",
            "-c:v",
            "h264_videotoolbox",
            "-b:v",
            "1500k",
        ])
        .args(["-c:a", "aac_at", "-b:a", "128k", "-f", "mp4"])
        .arg(&plain)
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = encoder.stdin.take().unwrap();
    let mut frame = vec![255_u8; width * height * 4];
    for number in 0..frames {
        for y in 0..height {
            for x in 0..width {
                let bar = x * BARS / width;
                let shade = if number >> (BARS - 1 - bar) & 1 == 1 {
                    235
                } else {
                    20
                };
                let at = (y * width + x) * 4;
                frame[at..at + 3].fill(shade);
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

    if turned {
        let done = ff
            .command()
            .args(["-y", "-display_rotation:v:0", "90", "-i"])
            .arg(&plain)
            .args(["-c", "copy", "-f", "mov"])
            .arg(out)
            .output()
            .unwrap();
        assert!(
            done.status.success(),
            "{}",
            String::from_utf8_lossy(&done.stderr)
        );
    } else {
        fs::rename(&plain, out).unwrap();
    }
}

/// The number a frame shows. `across` reads the bars left to right; otherwise
/// they are read down the frame, in whichever direction gives `near`.
fn number_in(rgba: &[u8], width: usize, height: usize, across: bool) -> u32 {
    let mut number = 0;
    for bar in 0..BARS {
        let along = |length: usize| (2 * bar + 1) * length / (2 * BARS);
        let (x, y) = if across {
            (along(width), height / 3)
        } else {
            (width / 2, along(height))
        };
        let at = (y * width + x) * 4;
        let light = u32::from(rgba[at]) + u32::from(rgba[at + 1]) + u32::from(rgba[at + 2]);
        number = number << 1 | u32::from(light > 3 * 128);
    }
    number
}

fn reversed(number: u32) -> u32 {
    number.reverse_bits() >> (32 - BARS)
}

/// Every frame of a finished video, decoded at its own rate to `width`×`height`.
fn frames_of(ff: &Ffmpeg, video: &Path, fps: u32, width: u32, height: u32) -> Vec<Vec<u8>> {
    let mut stream = ff
        .decode_video(video, Flicks::ZERO, fps, width, height)
        .unwrap();
    let mut frames = Vec::new();
    let mut frame = Vec::new();
    while stream.next_frame(&mut frame).unwrap() {
        frames.push(frame.clone());
    }
    frames
}

/// When each stretch of sound starts in a finished video, in seconds.
fn beep_starts(ff: &Ffmpeg, video: &Path) -> Vec<f64> {
    let mut bytes = Vec::new();
    ff.decode_audio(video)
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    let left: Vec<f32> = bytes
        .as_chunks::<8>()
        .0
        .iter()
        .map(|frame| f32::from_le_bytes([frame[0], frame[1], frame[2], frame[3]]).abs())
        .collect();
    // A beep is far louder than the hum under it, whatever gain the export applied.
    let loud = left.iter().copied().fold(0.0_f32, f32::max) * 0.5;
    let mut starts = Vec::new();
    let mut quiet_for = usize::MAX / 2;
    for (n, value) in left.iter().enumerate() {
        if *value > loud {
            if quiet_for > 4_800 {
                starts.push(n as f64 / 48_000.0);
            }
            quiet_for = 0;
        } else {
            quiet_for += 1;
        }
    }
    starts
}

/// The engine as a new command would open it, with free stand-in providers.
fn open_engine(dir: &Path) -> Engine {
    let ff = ffmpeg();
    Engine::open(
        dir,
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

struct Made {
    _tmp: tempfile::TempDir,
    dir: PathBuf,
    engine: Engine,
}

/// A project whose only scene is a clip of `video` from `from` to `to` seconds.
fn project_with_clip(
    video: impl FnOnce(&Path) -> PathBuf,
    (from, to): (f64, f64),
    fps: u32,
    aspect: &str,
) -> Made {
    let ff = ffmpeg();
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("p.topslate");
    let mut spec = VideoSpec::parse(PROTO).unwrap();
    spec.front.scenes.truncate(1);
    spec.front.render.fps = fps;
    spec.front.render.primary_aspect_ratio = aspect.to_string();
    let mut store = ProjectStore::create(&dir, &spec).unwrap();
    let file = video(tmp.path());
    import_footage(&mut store, &ff, &file, &roomy).unwrap();
    drop(store);

    spec.front.schema_version = "1.1.0".to_string();
    let scene = &mut spec.front.scenes[0];
    scene.narration = String::new();
    scene.data_callout = None;
    scene.duration_sec = to - from;
    scene.footage = Some(FootageSpec {
        file: file.file_name().unwrap().to_string_lossy().into_owned(),
        in_sec: from,
        out_sec: to,
        reframe: Vec::new(),
    });
    fs::write(dir.join("video.spec.md"), spec.to_markdown()).unwrap();

    let engine = open_engine(&dir);
    Made {
        _tmp: tmp,
        dir,
        engine,
    }
}

async fn render(made: &Made, preset: &str) -> topslate_export::ExportReport {
    let mut reports = made
        .engine
        .render(&[preset.to_string()], &Cancel::new())
        .await
        .unwrap();
    let report = reports.remove(0);
    assert!(report.passed(), "{:#?}", report.checks);
    report
}

#[tokio::test]
async fn a_clip_from_two_seconds_shows_frame_48_first_and_the_out_points_frame_last() {
    let ff = ffmpeg();
    let made = project_with_clip(
        |dir| {
            let file = dir.join("numbered.mp4");
            numbered_video(&ffmpeg(), &file, (160, 90), 24, 144, &[], false);
            file
        },
        (2.0, 4.0),
        24,
        "16:9",
    );
    let report = render(&made, "draft-360").await;
    assert_eq!(report.frames, 48);
    let shown: Vec<u32> = frames_of(&ff, &report.video, 24, 160, 90)
        .iter()
        .map(|f| number_in(f, 160, 90, true))
        .collect();
    assert_eq!(shown, (48..96).collect::<Vec<u32>>());
}

#[tokio::test]
async fn sound_and_picture_stay_in_step_within_one_frame_over_sixty_seconds() {
    let ff = ffmpeg();
    // Beeps start exactly on source frames 240 and 1400; the clip starts at frame 24.
    let made = project_with_clip(
        |dir| {
            let file = dir.join("long.mp4");
            numbered_video(&ffmpeg(), &file, (160, 90), 24, 1_488, &[240, 1_400], false);
            file
        },
        (1.0, 61.0),
        24,
        "16:9",
    );
    let report = render(&made, "draft-360").await;
    assert_eq!(report.frames, 1_440);
    let shown: Vec<u32> = frames_of(&ff, &report.video, 24, 160, 90)
        .iter()
        .map(|f| number_in(f, 160, 90, true))
        .collect();
    let heard = beep_starts(&ff, &report.video);
    assert_eq!(shown.len(), 1_440);
    let odd: Vec<(usize, u32)> = shown
        .iter()
        .enumerate()
        .filter(|(k, n)| **n != 24 + *k as u32)
        .map(|(k, n)| (k, *n))
        .take(12)
        .collect();
    assert!(
        odd.is_empty(),
        "frames not showing their own number: {odd:?}"
    );
    assert_eq!(heard.len(), 2, "{heard:?}");
    for (beep, heard) in [240, 1_400].into_iter().zip(heard) {
        let seen = shown
            .iter()
            .position(|n| *n == beep)
            .expect("the frame is shown") as f64
            / 24.0;
        assert!(
            (heard - seen).abs() <= 1.0 / 24.0,
            "frame {beep} is shown at {seen:.3} s and heard at {heard:.3} s"
        );
    }
}

#[tokio::test]
async fn a_portrait_phone_video_in_a_vertical_project_fills_the_frame() {
    let ff = ffmpeg();
    let made = project_with_clip(
        |dir| {
            let file = dir.join("phone.mov");
            numbered_video(&ffmpeg(), &file, (160, 90), 30, 90, &[], true);
            file
        },
        (1.0, 2.5),
        30,
        "9:16",
    );
    let report = render(&made, "draft-360-vertical").await;
    let frames = frames_of(&ff, &report.video, 30, 90, 160);
    assert_eq!(frames.len(), 45);
    for (k, frame) in frames.iter().enumerate() {
        // Turned upright, the bars lie one above the other; either way up is the helper's reading
        // of the file's rotation, but it must be one of the two and the same for every frame.
        let wanted = 30 + k as u32;
        let read = number_in(frame, 90, 160, false);
        assert!(
            read == wanted || read == reversed(wanted),
            "frame {k} reads {read}, wanted {wanted}"
        );
        // No empty band at any edge: the corners are picture, not the background.
        for (x, y) in [(1, 1), (88, 1), (1, 158), (88, 158)] {
            let at = (y * 90 + x) * 4;
            let far = (0..3).any(|c| (i32::from(frame[at + c]) - i32::from(SLATE[c])).abs() > 12);
            let grey = (i32::from(frame[at]) - i32::from(frame[at + 2])).abs() < 12;
            assert!(far || grey, "the corner {x},{y} of frame {k} is background");
        }
    }
}

#[tokio::test]
async fn an_unchanged_footage_scene_is_reused_and_a_moved_in_point_is_drawn_again() {
    let made = project_with_clip(
        |dir| {
            let file = dir.join("numbered.mp4");
            numbered_video(&ffmpeg(), &file, (160, 90), 24, 144, &[], false);
            file
        },
        (2.0, 4.0),
        24,
        "16:9",
    );
    let pieces = || -> Vec<(PathBuf, SystemTime)> {
        let mut found: Vec<_> = fs::read_dir(made.dir.join("cache/segments"))
            .unwrap()
            .map(|e| e.unwrap())
            .map(|e| (e.path(), e.metadata().unwrap().modified().unwrap()))
            .collect();
        found.sort();
        found
    };
    render(&made, "draft-360").await;
    let first = pieces();
    assert_eq!(first.len(), 1);
    render(&made, "draft-360").await;
    assert_eq!(pieces(), first, "nothing was drawn again");

    // The same length from a different in point is a different piece.
    let spec = fs::read_to_string(made.dir.join("video.spec.md")).unwrap();
    let moved = spec
        .replace("in: 2.0", "in: 3.0")
        .replace("out: 4.0", "out: 5.0");
    assert_ne!(moved, spec);
    fs::write(made.dir.join("video.spec.md"), moved).unwrap();
    render(&made, "draft-360").await;
    let third = pieces();
    assert_eq!(third.len(), 1);
    assert_ne!(third[0].0, first[0].0);
}

#[tokio::test]
async fn a_clip_cut_in_two_renders_the_same_frames_as_before_the_cut() {
    let ff = ffmpeg();
    let mut made = project_with_clip(
        |dir| {
            let file = dir.join("numbered.mp4");
            numbered_video(&ffmpeg(), &file, (160, 90), 24, 144, &[], false);
            file
        },
        (1.0, 5.0),
        24,
        "16:9",
    );
    let shown = |video: &Path| -> Vec<u32> {
        frames_of(&ff, video, 24, 160, 90)
            .iter()
            .map(|f| number_in(f, 160, 90, true))
            .collect()
    };
    let whole = shown(&render(&made, "draft-360").await.video);
    assert_eq!(whole, (24..120).collect::<Vec<u32>>());

    // Cut 1.5 s into the clip (not on a second, so the second half starts mid-way).
    let mut store = ProjectStore::open(&made.dir).unwrap();
    let revision = store.revision();
    store
        .apply(
            topslate_core::Command::SplitScene {
                at: Flicks::from_millis(1_500),
                left_id: topslate_core::SceneId::new("first_half"),
                right_id: topslate_core::SceneId::new("second_half"),
            },
            revision,
        )
        .unwrap();
    assert_eq!(store.project().sequence.scenes.len(), 2);
    drop(store);
    // The edit was made as another command would make it; open the project afresh.
    made.engine = open_engine(&made.dir);
    let spec = fs::read_to_string(made.dir.join("video.spec.md")).unwrap();
    assert!(
        spec.contains("in: 2.5") && spec.contains("out: 5.0"),
        "{spec}"
    );

    assert_eq!(shown(&render(&made, "draft-360").await.video), whole);
}
