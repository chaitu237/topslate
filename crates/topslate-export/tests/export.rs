//! Whole exports, through the real helper, at a small size to stay quick.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use topslate_core::testing::seed_project_with_media;
use topslate_core::{AssetHash, Flicks, Project, SceneId, WordCue};
use topslate_data::{Data, ExportPreset};
use topslate_export::{Cancel, ExportError, ExportRequest, FileAudio, export, srt, vtt};
use topslate_media::{Ffmpeg, Limits, Picture};
use topslate_render::{
    Compositor, CpuCompositor, Frame, PictureSource, RenderError, RenderInputs, Target,
};

fn ffmpeg() -> Ffmpeg {
    Ffmpeg::locate().unwrap_or_else(|e| panic!("{e}. Build it with: bash tools/ffmpeg/build.sh"))
}

struct Pictures(HashMap<AssetHash, Arc<Picture>>);

impl PictureSource for Pictures {
    fn picture(&self, asset: &AssetHash) -> Result<Arc<Picture>, RenderError> {
        self.0
            .get(asset)
            .cloned()
            .ok_or_else(|| RenderError::PictureUnavailable(asset.clone(), "missing".into()))
    }
}

/// Three scenes of two seconds, with pictures, voice tones and captions.
struct Fixture {
    _tmp: tempfile::TempDir,
    project: Project,
    pictures: Pictures,
    cues: BTreeMap<SceneId, Vec<WordCue>>,
    voices: HashMap<AssetHash, PathBuf>,
    out: PathBuf,
    work: PathBuf,
    segments: PathBuf,
    draw_threads: usize,
    data: Data,
}

fn fixture() -> Fixture {
    let ff = ffmpeg();
    let tmp = tempfile::tempdir().unwrap();
    let mut project = seed_project_with_media();
    project.sequence.scenes.truncate(3);
    let mut pictures = HashMap::new();
    let mut voices = HashMap::new();
    let mut cues = BTreeMap::new();
    for (i, scene) in project.sequence.scenes.iter_mut().enumerate() {
        scene.duration = Flicks::from_millis(2_000);
        let shade = 60 + 50 * i as u8;
        pictures.insert(
            scene.picture.clone().unwrap(),
            Arc::new(Picture {
                width: 320,
                height: 180,
                rgba: [shade, 90, 160, 255].repeat(320 * 180),
            }),
        );
        let tone = tmp.path().join(format!("voice-{i}.wav"));
        ff.test_tone(&tone, Flicks::from_millis(1_800), 300 + 100 * i as u32)
            .unwrap();
        voices.insert(scene.voice.clone().unwrap(), tone);
        cues.insert(
            scene.id.clone(),
            vec![
                WordCue {
                    word: format!("Scene{i}"),
                    start: Flicks::ZERO,
                    end: Flicks::from_millis(900),
                },
                WordCue {
                    word: "words".into(),
                    start: Flicks::from_millis(900),
                    end: Flicks::from_millis(1_800),
                },
            ],
        );
    }
    let out = tmp.path().join("renders");
    let work = tmp.path().join("work");
    let segments = tmp.path().join("segments");
    fs::create_dir_all(&out).unwrap();
    fs::create_dir_all(&work).unwrap();
    Fixture {
        _tmp: tmp,
        project,
        pictures: Pictures(pictures),
        cues,
        voices,
        out,
        work,
        segments,
        draw_threads: 8,
        data: topslate_data::load().unwrap(),
    }
}

fn preset<'a>(f: &'a Fixture, name: &str) -> &'a ExportPreset {
    f.data.preset(name).unwrap()
}

fn files_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn run(
    f: &Fixture,
    ff: &Ffmpeg,
    compositor: &dyn Compositor,
    preset_name: &str,
    cancel: &Cancel,
    progress: &(dyn Fn(u64, u64) + Sync),
) -> Result<topslate_export::ExportReport, ExportError> {
    run_preset(f, ff, compositor, preset(f, preset_name), cancel, progress)
}

fn run_preset(
    f: &Fixture,
    ff: &Ffmpeg,
    compositor: &dyn Compositor,
    preset: &ExportPreset,
    cancel: &Cancel,
    progress: &(dyn Fn(u64, u64) + Sync),
) -> Result<topslate_export::ExportReport, ExportError> {
    let voices = f.voices.clone();
    let audio = FileAudio::new(ff.clone(), move |hash| voices.get(hash).cloned());
    export(
        ff,
        &ExportRequest {
            inputs: RenderInputs {
                project: &f.project,
                cues: &f.cues,
                pictures: &f.pictures,
                footage: &topslate_render::NoFootage,
            },
            compositor,
            audio: &audio,
            levels: &f.data.audio,
            preset,
            target_lufs: -14,
            max_caption_chars: 32,
            max_draw_threads: f.draw_threads,
            out_dir: &f.out,
            base_name: "my video",
            work_dir: &f.work,
            segment_dir: &f.segments,
            cancel,
            progress,
            copy_from: None,
        },
    )
}

#[test]
fn exports_a_playable_mp4_that_passes_its_own_checks() {
    let f = fixture();
    let ff = ffmpeg();
    let compositor = CpuCompositor::new(&f.data).unwrap();
    let report = run(
        &f,
        &ff,
        &compositor,
        "draft-360",
        &Cancel::new(),
        &|_, _| {},
    )
    .unwrap();
    assert!(report.passed(), "{:#?}", report.checks);
    assert_eq!(report.frames, 144);
    assert_eq!(report.video, f.out.join("my video.draft-360.mp4"));
    let streams = ff.streams(&report.video).unwrap();
    let kinds: Vec<(&str, &str)> = streams
        .iter()
        .map(|s| (s.kind.as_str(), s.codec.as_str()))
        .collect();
    assert_eq!(kinds, [("video", "h264"), ("audio", "aac")]);
    assert_eq!(
        (streams[0].width, streams[0].height),
        (Some(640), Some(360))
    );
    assert_eq!(
        files_in(&f.out),
        [
            "my video.draft-360.mp4",
            "my video.draft-360.srt",
            "my video.draft-360.vtt"
        ]
    );
    assert!(files_in(&f.work).is_empty(), "{:?}", files_in(&f.work));
    assert!(report.speed() > 0.0);
}

#[test]
fn measured_loudness_is_near_the_target() {
    let f = fixture();
    let ff = ffmpeg();
    let compositor = CpuCompositor::new(&f.data).unwrap();
    let report = run(
        &f,
        &ff,
        &compositor,
        "draft-360",
        &Cancel::new(),
        &|_, _| {},
    )
    .unwrap();
    let measured = report.loudness;
    assert!(
        (measured.integrated_lufs + 14.0).abs() <= 1.0 || measured.true_peak_dbtp >= -1.5,
        "{measured:?}"
    );
}

#[test]
fn the_vertical_preset_gives_a_vertical_file() {
    let f = fixture();
    let ff = ffmpeg();
    let compositor = CpuCompositor::new(&f.data).unwrap();
    let report = run(
        &f,
        &ff,
        &compositor,
        "draft-360-vertical",
        &Cancel::new(),
        &|_, _| {},
    )
    .unwrap();
    let streams = ff.streams(&report.video).unwrap();
    assert_eq!(
        (streams[0].width, streams[0].height),
        (Some(360), Some(640))
    );
    assert!(report.passed(), "{:#?}", report.checks);
}

#[test]
fn cancelling_leaves_no_file() {
    let f = fixture();
    let ff = ffmpeg();
    let compositor = CpuCompositor::new(&f.data).unwrap();
    let cancel = Cancel::new();
    let trigger = cancel.clone();
    let result = run(
        &f,
        &ff,
        &compositor,
        "draft-360",
        &cancel,
        &move |done, _| {
            if done == 10 {
                trigger.cancel();
            }
        },
    );
    assert!(matches!(result, Err(ExportError::Cancelled)), "{result:?}");
    assert!(files_in(&f.out).is_empty(), "{:?}", files_in(&f.out));
    assert!(files_in(&f.work).is_empty(), "{:?}", files_in(&f.work));
}

#[test]
fn an_encoder_that_dies_leaves_no_file() {
    let f = fixture();
    let real = ffmpeg();
    let bin = f.work.parent().unwrap().join("broken-bin");
    fs::create_dir_all(&bin).unwrap();
    for name in ["ffmpeg", "ffprobe"] {
        let path = bin.join(name);
        fs::write(
            &path,
            "#!/bin/sh\ncase \"$*\" in *-buildconf*) echo configuration; exit 0;; esac\n\
             head -c 1000000 > /dev/null\necho 'encoder fell over' >&2\nexit 1\n",
        )
        .unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let broken = Ffmpeg::at(&bin, Limits::default()).unwrap();
    let compositor = CpuCompositor::new(&f.data).unwrap();
    // The voices are still read with the working helper.
    let voices = f.voices.clone();
    let audio = FileAudio::new(real.clone(), move |hash| voices.get(hash).cloned());
    let result = export(
        &broken,
        &ExportRequest {
            inputs: RenderInputs {
                project: &f.project,
                cues: &f.cues,
                pictures: &f.pictures,
                footage: &topslate_render::NoFootage,
            },
            compositor: &compositor,
            audio: &audio,
            levels: &f.data.audio,
            preset: preset(&f, "draft-360"),
            target_lufs: -14,
            max_caption_chars: 32,
            max_draw_threads: f.draw_threads,
            out_dir: &f.out,
            base_name: "my video",
            work_dir: &f.work,
            segment_dir: &f.segments,
            cancel: &Cancel::new(),
            progress: &|_, _| {},
            copy_from: None,
        },
    );
    match result {
        Err(ExportError::Encoder(reason)) => assert!(reason.contains("fell over"), "{reason}"),
        other => panic!("{other:?}"),
    }
    assert!(files_in(&f.out).is_empty(), "{:?}", files_in(&f.out));
    assert!(files_in(&f.work).is_empty(), "{:?}", files_in(&f.work));
}

/// Paints each frame a flat grey that encodes its number, and counts how far
/// rendering runs ahead of what the encoder has taken.
struct Numbered {
    rendered: AtomicU64,
    written: Arc<AtomicU64>,
    furthest_ahead: AtomicU64,
    calls: AtomicUsize,
}

impl Compositor for Numbered {
    fn fingerprint(&self) -> String {
        "numbered".to_string()
    }

    fn frame(
        &self,
        inputs: &RenderInputs<'_>,
        at: Flicks,
        target: &Target,
    ) -> Result<Frame, RenderError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let index = at.to_frames(inputs.project.fps) as u64;
        let ahead =
            self.rendered.fetch_add(1, Ordering::SeqCst) + 1 - self.written.load(Ordering::SeqCst);
        self.furthest_ahead.fetch_max(ahead, Ordering::SeqCst);
        let level = (index * 255 / 143) as u8;
        let (w, h) = (target.size.width, target.size.height);
        Ok(Frame {
            size: target.size,
            rgba: [level, level, level, 255].repeat((w * h) as usize),
        })
    }
}

#[test]
fn frames_reach_the_encoder_in_order_and_rendering_never_runs_far_ahead() {
    let f = fixture();
    let ff = ffmpeg();
    let written = Arc::new(AtomicU64::new(0));
    let numbered = Numbered {
        rendered: AtomicU64::new(0),
        written: written.clone(),
        furthest_ahead: AtomicU64::new(0),
        calls: AtomicUsize::new(0),
    };
    let report = run(
        &f,
        &ff,
        &numbered,
        "draft-360",
        &Cancel::new(),
        &move |done, _| written.store(done, Ordering::SeqCst),
    )
    .unwrap();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()) as u64;
    let ahead = numbered.furthest_ahead.load(Ordering::SeqCst);
    assert!(
        ahead <= 2 * threads + 2,
        "{ahead} frames ahead with {threads} threads"
    );

    // Decode every frame at 4x4 and read the luma level of a few. A flat grey of level g is
    // stored as 16 + g * 219 / 255 (BT.709, limited range).
    let mut command = ff.command();
    command
        .arg("-i")
        .arg(&report.video)
        .args([
            "-vf",
            "scale=4:4",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "yuv420p",
            "-",
        ])
        .stdout(std::process::Stdio::piped());
    let mut child = command.spawn().unwrap();
    let mut levels = Vec::new();
    child
        .stdout
        .take()
        .unwrap()
        .read_to_end(&mut levels)
        .unwrap();
    assert!(child.wait().unwrap().success());
    // A 4x4 picture is 16 luma and 8 chroma bytes.
    assert_eq!(levels.len(), 144 * 24);
    for index in [0_usize, 50, 143] {
        let expected = 16 + (index * 219 / 143) as i32;
        let got = i32::from(levels[index * 24 + 5]);
        assert!(
            (got - expected).abs() <= 6,
            "frame {index}: {got} for {expected}"
        );
    }
}

#[test]
fn a_project_with_a_missing_picture_is_refused_before_any_work() {
    let mut f = fixture();
    f.project.sequence.scenes[1].picture = None;
    let ff = ffmpeg();
    let numbered = Numbered {
        rendered: AtomicU64::new(0),
        written: Arc::new(AtomicU64::new(0)),
        furthest_ahead: AtomicU64::new(0),
        calls: AtomicUsize::new(0),
    };
    let result = run(&f, &ff, &numbered, "draft-360", &Cancel::new(), &|_, _| {});
    assert!(matches!(result, Err(ExportError::Blocked(_))), "{result:?}");
    assert_eq!(numbered.calls.load(Ordering::SeqCst), 0);
    assert!(files_in(&f.out).is_empty());
}

#[test]
fn caption_files_follow_the_spoken_phrases() {
    let f = fixture();
    let ff = ffmpeg();
    let compositor = CpuCompositor::new(&f.data).unwrap();
    let report = run(
        &f,
        &ff,
        &compositor,
        "draft-360",
        &Cancel::new(),
        &|_, _| {},
    )
    .unwrap();
    let text = fs::read_to_string(&report.srt).unwrap();
    assert!(
        text.starts_with("1\n00:00:00,000 --> 00:00:01,800\nScene0 words\n"),
        "{text}"
    );
    assert!(
        text.contains("3\n00:00:04,000 --> 00:00:05,800\nScene2 words\n"),
        "{text}"
    );
    assert!(
        fs::read_to_string(&report.vtt)
            .unwrap()
            .starts_with("WEBVTT\n\n00:00:00.000 --> 00:00:01.800\n")
    );
}

#[test]
fn srt_and_vtt_are_well_formed() {
    let lines = [
        (
            Flicks::from_millis(0),
            Flicks::from_millis(1_500),
            "Hello there".to_string(),
        ),
        (
            Flicks::from_millis(3_723_004),
            Flicks::from_millis(3_724_000),
            "Later".to_string(),
        ),
    ];
    assert_eq!(
        srt(&lines),
        "1\n00:00:00,000 --> 00:00:01,500\nHello there\n\n2\n01:02:03,004 --> 01:02:04,000\nLater\n"
    );
    assert_eq!(
        vtt(&lines),
        "WEBVTT\n\n00:00:00.000 --> 00:00:01.500\nHello there\n\n01:02:03.004 --> 01:02:04.000\nLater\n"
    );
    assert_eq!(srt(&[]), "");
    assert_eq!(vtt(&[]), "WEBVTT\n");
}

/// A steady quiet tone with one 10 ms click near the start, as 16-bit stereo at 48 kHz.
fn tone_with_a_click(path: &Path, tone: f32, click: f32) {
    let frames = 48_000 * 18 / 10;
    let mut data = Vec::with_capacity(frames * 4);
    for i in 0..frames {
        let level = if (24_000..24_480).contains(&i) {
            click
        } else {
            tone
        };
        let value = level * (i as f32 * 440.0 * std::f32::consts::TAU / 48_000.0).sin();
        let sample = (value * 32_767.0) as i16;
        data.extend_from_slice(&sample.to_le_bytes());
        data.extend_from_slice(&sample.to_le_bytes());
    }
    let mut wav = Vec::with_capacity(44 + data.len());
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16_u32.to_le_bytes());
    wav.extend_from_slice(&1_u16.to_le_bytes());
    wav.extend_from_slice(&2_u16.to_le_bytes());
    wav.extend_from_slice(&48_000_u32.to_le_bytes());
    wav.extend_from_slice(&(48_000_u32 * 4).to_le_bytes());
    wav.extend_from_slice(&4_u16.to_le_bytes());
    wav.extend_from_slice(&16_u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(data.len() as u32).to_le_bytes());
    wav.extend_from_slice(&data);
    fs::write(path, wav).unwrap();
}

#[test]
fn one_loud_click_does_not_make_the_whole_video_quiet() {
    // Seen in a real run: a 10 ms click in one voice, 3 dB above everything else, held the
    // whole video 3.8 dB under its target and the file then failed its own check.
    let mut f = fixture();
    let ff = ffmpeg();
    let dir = f.out.parent().unwrap().to_path_buf();
    let hashes: Vec<AssetHash> = f.voices.keys().cloned().collect();
    for (i, hash) in hashes.into_iter().enumerate() {
        let path = dir.join(format!("clicky-{i}.wav"));
        // Only the first voice has the click: about 18 dB above the tone.
        tone_with_a_click(&path, 0.05, if i == 0 { 0.4 } else { 0.05 });
        f.voices.insert(hash, path);
    }
    let compositor = CpuCompositor::new(&f.data).unwrap();
    let report = run(
        &f,
        &ff,
        &compositor,
        "draft-360",
        &Cancel::new(),
        &|_, _| {},
    )
    .unwrap();
    let measured = report.loudness;
    assert!(report.passed(), "{:?}", report.checks);
    assert!(
        (measured.integrated_lufs + 14.0).abs() <= 1.0,
        "the video should be at its target: {measured:?}"
    );
    assert!(measured.true_peak_dbtp <= -1.0, "{measured:?}");
}

fn counting() -> Numbered {
    Numbered {
        rendered: AtomicU64::new(0),
        written: Arc::new(AtomicU64::new(0)),
        furthest_ahead: AtomicU64::new(0),
        calls: AtomicUsize::new(0),
    }
}

fn drawn(compositor: &Numbered) -> usize {
    compositor.calls.load(Ordering::SeqCst)
}

/// Every frame of a finished video, shrunk, so two videos can be compared.
fn decoded(ff: &Ffmpeg, video: &Path) -> Vec<u8> {
    let mut child = ff
        .command()
        .arg("-i")
        .arg(video)
        .args([
            "-map",
            "0:v",
            "-vf",
            "scale=64:36",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgb24",
            "-",
        ])
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut bytes = Vec::new();
    child
        .stdout
        .take()
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    assert!(child.wait().unwrap().success());
    bytes
}

#[test]
fn a_second_export_with_nothing_changed_draws_no_frame() {
    let f = fixture();
    let ff = ffmpeg();
    let first = counting();
    let a = run(&f, &ff, &first, "draft-360", &Cancel::new(), &|_, _| {}).unwrap();
    assert_eq!(drawn(&first), 144);
    let before = decoded(&ff, &a.video);
    assert_eq!(before.len(), 144 * 64 * 36 * 3);

    let second = counting();
    let b = run(&f, &ff, &second, "draft-360", &Cancel::new(), &|_, _| {}).unwrap();
    assert_eq!(drawn(&second), 0, "frames drawn again");
    assert!(b.passed(), "{:?}", b.checks);
    assert!(
        decoded(&ff, &b.video) == before,
        "the frames are not identical"
    );
}

#[test]
fn after_one_scene_changes_only_that_scene_is_drawn() {
    let mut f = fixture();
    let ff = ffmpeg();
    let first = counting();
    run(&f, &ff, &first, "draft-360", &Cancel::new(), &|_, _| {}).unwrap();
    assert_eq!(files_in(&f.segments).len(), 3);

    let scene = &mut f.project.sequence.scenes[1];
    scene.camera_rig = if scene.camera_rig == "closeup_85mm" {
        "push_in_35mm"
    } else {
        "closeup_85mm"
    }
    .to_string();
    let second = counting();
    let b = run(&f, &ff, &second, "draft-360", &Cancel::new(), &|_, _| {}).unwrap();
    assert_eq!(drawn(&second), 48, "one scene of 48 frames");
    assert!(b.passed(), "{:?}", b.checks);
    // The piece that is no longer used is gone, so the folder does not grow with every edit.
    assert_eq!(files_in(&f.segments).len(), 3);
}

#[test]
fn a_piece_that_was_deleted_is_made_again_and_only_that_one() {
    let f = fixture();
    let ff = ffmpeg();
    run(
        &f,
        &ff,
        &counting(),
        "draft-360",
        &Cancel::new(),
        &|_, _| {},
    )
    .unwrap();
    let names = files_in(&f.segments);
    assert_eq!(names.len(), 3);
    fs::remove_file(f.segments.join(&names[1])).unwrap();

    let again = counting();
    let b = run(&f, &ff, &again, "draft-360", &Cancel::new(), &|_, _| {}).unwrap();
    assert_eq!(drawn(&again), 48);
    assert!(b.passed(), "{:?}", b.checks);
    assert_eq!(files_in(&f.segments), names);
}

/// Paints flat frames slowly enough that frames drawn at the same time overlap, and counts the most
/// that were being drawn together.
struct Overlap {
    now: AtomicUsize,
    most: AtomicUsize,
}

impl Compositor for Overlap {
    fn fingerprint(&self) -> String {
        "overlap".to_string()
    }

    fn frame(
        &self,
        _inputs: &RenderInputs<'_>,
        _at: Flicks,
        target: &Target,
    ) -> Result<Frame, RenderError> {
        let together = self.now.fetch_add(1, Ordering::SeqCst) + 1;
        self.most.fetch_max(together, Ordering::SeqCst);
        std::thread::sleep(std::time::Duration::from_millis(4));
        self.now.fetch_sub(1, Ordering::SeqCst);
        let (w, h) = (target.size.width, target.size.height);
        Ok(Frame {
            size: target.size,
            rgba: [90, 90, 90, 255].repeat((w * h) as usize),
        })
    }
}

#[test]
fn no_more_threads_draw_frames_at_once_than_the_limit_allows() {
    // Measured on the real sample: more than 4 drawing threads made renders no faster, and used 25 percent
    // more processor time and up to twice the memory. The limit must hold however many cores there are.
    for limit in [1_usize, 2] {
        let mut f = fixture();
        f.draw_threads = limit;
        let ff = ffmpeg();
        let overlap = Overlap {
            now: AtomicUsize::new(0),
            most: AtomicUsize::new(0),
        };
        run(&f, &ff, &overlap, "draft-360", &Cancel::new(), &|_, _| {}).unwrap();
        let most = overlap.most.load(Ordering::SeqCst);
        assert!(
            most <= limit,
            "{most} frames were drawn at once with a limit of {limit}"
        );
    }
}

#[test]
fn the_moj_and_sharechat_presets_give_full_vertical_files_that_pass_their_checks() {
    let f = fixture();
    let ff = ffmpeg();
    let compositor = CpuCompositor::new(&f.data).unwrap();
    for name in ["moj-vertical", "sharechat-vertical"] {
        let report = run(&f, &ff, &compositor, name, &Cancel::new(), &|_, _| {}).unwrap();
        assert!(report.passed(), "{name}: {:#?}", report.checks);
        let streams = ff.streams(&report.video).unwrap();
        assert_eq!(
            (streams[0].width, streams[0].height),
            (Some(1080), Some(1920)),
            "{name}"
        );
    }
    // ShareChat publishes a 50 MB limit, and its export checks the file against it.
    let report = run(
        &f,
        &ff,
        &compositor,
        "sharechat-vertical",
        &Cancel::new(),
        &|_, _| {},
    )
    .unwrap();
    let size = report
        .checks
        .iter()
        .find(|c| c.name == "file size")
        .unwrap();
    assert!(size.passed && size.detail.contains("50000000"), "{size:?}");
}

#[test]
fn a_file_larger_than_its_presets_limit_fails_its_size_check() {
    let f = fixture();
    let ff = ffmpeg();
    let compositor = CpuCompositor::new(&f.data).unwrap();
    let mut tight = preset(&f, "draft-360").clone();
    tight.max_bytes = Some(1_000);
    let report = run_preset(&f, &ff, &compositor, &tight, &Cancel::new(), &|_, _| {}).unwrap();
    let size = report
        .checks
        .iter()
        .find(|c| c.name == "file size")
        .unwrap();
    assert!(!size.passed, "{size:?}");
    assert!(!report.passed());
    // A preset with no limit has no such check.
    let report = run(
        &f,
        &ff,
        &compositor,
        "draft-360",
        &Cancel::new(),
        &|_, _| {},
    )
    .unwrap();
    assert!(report.checks.iter().all(|c| c.name != "file size"));
}
