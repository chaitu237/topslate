//! D1: importing video files, with a proxy when one is needed.

use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;
use topslate_core::Flicks;
use topslate_media::{Ffmpeg, MediaKind};
use topslate_pipeline::{PipelineError, import_footage, list_footage};
use topslate_spec::VideoSpec;
use topslate_store::ProjectStore;

const PROTO: &str = include_str!("../../topslate-spec/tests/fixtures/prototype.video.spec.md");

fn ffmpeg() -> Ffmpeg {
    Ffmpeg::locate().unwrap_or_else(|e| panic!("{e}. Build it with: bash tools/ffmpeg/build.sh"))
}

fn project() -> (TempDir, PathBuf, ProjectStore) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("p.topslate");
    let store = ProjectStore::create(&dir, &VideoSpec::parse(PROTO).unwrap()).unwrap();
    (tmp, dir, store)
}

/// Plenty of room, so the disk on the machine running the tests does not matter.
fn roomy(_: &Path) -> std::io::Result<u64> {
    Ok(u64::MAX / 2)
}

fn run(ff: &Ffmpeg, args: &[&str]) {
    let out = ff.command().args(args).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A test video: H.264 picture, and AAC sound when `sound` is set.
fn make_video(ff: &Ffmpeg, out: &Path, size: &str, rate: &str, seconds: &str, sound: bool) {
    let picture = format!("testsrc2=size={size}:rate={rate}:duration={seconds}");
    let tone = format!("sine=frequency=440:sample_rate=48000:duration={seconds}");
    let mut args = vec!["-y", "-f", "lavfi", "-i", &picture];
    if sound {
        args.extend(["-f", "lavfi", "-i", &tone, "-c:a", "aac_at"]);
    }
    let out = out.to_str().unwrap();
    args.extend([
        "-vf",
        "format=yuv420p",
        "-c:v",
        "h264_videotoolbox",
        "-b:v",
        "1M",
        // One time unit for every test file, so that two of them joined
        // without re-encoding keep their frames' real spacing.
        "-video_track_timescale",
        "600",
        "-f",
        "mp4",
        out,
    ]);
    run(ff, &args);
}

fn media_files(dir: &Path) -> usize {
    fn count(path: &Path) -> usize {
        match fs::read_dir(path) {
            Ok(entries) => entries
                .map(|e| e.unwrap().path())
                .map(|p| if p.is_dir() { count(&p) } else { 1 })
                .sum(),
            Err(_) => 0,
        }
    }
    count(&dir.join("media")) + count(&dir.join("proxies"))
}

fn ms(f: Flicks) -> i64 {
    f.to_millis()
}

#[test]
fn a_made_video_imports_with_its_length_size_rate_and_sound() {
    let ff = ffmpeg();
    let (tmp, dir, mut store) = project();
    let file = tmp.path().join("talk.mp4");
    make_video(&ff, &file, "320x180", "25", "2", true);

    let imported = import_footage(&mut store, &ff, &file, &roomy).unwrap();
    let probe = &imported.probe;
    assert_eq!(probe.kind, MediaKind::Video);
    assert_eq!(probe.codec, "h264");
    assert_eq!((probe.width, probe.height), (Some(320), Some(180)));
    let length = ms(probe.duration.unwrap());
    assert!((1_960..=2_040).contains(&length), "{length} ms");
    let video = probe.video.as_ref().expect("video details");
    assert_eq!(video.container, "mp4");
    assert_eq!(video.frame_rate, (25, 1));
    assert!(!video.variable_rate);
    assert_eq!(video.rotation, 0);
    assert_eq!(video.audio_tracks, 1);
    assert_eq!(probe.display_size(), Some((320, 180)));
    assert!(
        imported.proxy.is_none(),
        "a small, steady H.264 file needs no proxy"
    );
    assert!(
        store
            .asset_path(&imported.asset)
            .unwrap()
            .starts_with(dir.join("media"))
    );

    // What was found is kept with the project.
    let listed = list_footage(&store).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].asset, imported.asset);
    assert_eq!(listed[0].name, "talk.mp4");
    assert_eq!(listed[0].probe.as_ref(), Some(&imported.probe));
}

#[test]
fn a_phone_video_with_rotation_is_recorded_as_portrait() {
    let ff = ffmpeg();
    let (tmp, _dir, mut store) = project();
    let flat = tmp.path().join("flat.mp4");
    make_video(&ff, &flat, "320x180", "30", "1", false);
    let phone = tmp.path().join("phone.mov");
    run(
        &ff,
        &[
            "-y",
            "-display_rotation:v:0",
            "90",
            "-i",
            flat.to_str().unwrap(),
            "-c",
            "copy",
            "-f",
            "mov",
            phone.to_str().unwrap(),
        ],
    );

    let imported = import_footage(&mut store, &ff, &phone, &roomy).unwrap();
    let video = imported.probe.video.as_ref().unwrap();
    assert_eq!(video.container, "mov");
    assert!(
        video.rotation == 90 || video.rotation == 270,
        "rotation {}",
        video.rotation
    );
    assert_eq!(imported.probe.display_size(), Some((180, 320)));
    assert_eq!(video.audio_tracks, 0);
}

#[test]
fn a_variable_rate_file_gets_a_steady_proxy_of_the_same_length() {
    let ff = ffmpeg();
    let (tmp, dir, mut store) = project();
    let fast = tmp.path().join("fast.mp4");
    let slow = tmp.path().join("slow.mp4");
    make_video(&ff, &fast, "320x180", "30", "1", false);
    make_video(&ff, &slow, "320x180", "10", "1", false);
    let list = tmp.path().join("parts.txt");
    fs::write(
        &list,
        format!("file '{}'\nfile '{}'\n", fast.display(), slow.display()),
    )
    .unwrap();
    let mixed = tmp.path().join("mixed.mp4");
    run(
        &ff,
        &[
            "-y",
            "-f",
            "concat",
            "-safe",
            "0",
            "-i",
            list.to_str().unwrap(),
            "-c",
            "copy",
            "-f",
            "mp4",
            mixed.to_str().unwrap(),
        ],
    );

    let imported = import_footage(&mut store, &ff, &mixed, &roomy).unwrap();
    assert!(imported.probe.video.as_ref().unwrap().variable_rate);
    let proxy = imported.proxy.expect("a variable-rate file gets a proxy");
    assert!(proxy.starts_with(dir.join("proxies")));

    let original = ff.probe(&mixed).unwrap();
    let made = ff.probe(&proxy).unwrap();
    assert!(!made.video.as_ref().unwrap().variable_rate);
    let (a, b) = (ms(original.duration.unwrap()), ms(made.duration.unwrap()));
    // One frame at the fastest rate the file uses, 30 a second.
    assert!((a - b).abs() <= 34, "original {a} ms, proxy {b} ms");
}

#[test]
fn a_file_larger_than_1080p_gets_a_960_by_540_proxy() {
    let ff = ffmpeg();
    let (tmp, _dir, mut store) = project();
    let big = tmp.path().join("big.mp4");
    make_video(&ff, &big, "2560x1440", "25", "0.4", true);

    let imported = import_footage(&mut store, &ff, &big, &roomy).unwrap();
    let proxy = imported.proxy.expect("larger than 1080p gets a proxy");
    let made = ff.probe(&proxy).unwrap();
    assert_eq!((made.width, made.height), (Some(960), Some(540)));
    assert_eq!(made.codec, "h264");
    assert_eq!(made.video.as_ref().unwrap().audio_tracks, 1);
}

#[test]
fn what_cannot_be_read_is_refused_before_anything_is_copied() {
    let ff = ffmpeg();
    let (tmp, dir, mut store) = project();

    // A WebM file: the helper has no reader for it.
    let webm = tmp.path().join("clip.webm");
    fs::write(
        &webm,
        b"\x1A\x45\xDF\xA3\x9F\x42\x86\x81\x01\x42\xF7\x81\x01webm",
    )
    .unwrap();
    // A text file named like a video.
    let text = tmp.path().join("notes.mp4");
    fs::write(&text, "These are my notes, not a video.").unwrap();
    // A video whose picture is in a format this version does not accept.
    let mjpeg = tmp.path().join("old-camera.mov");
    run(
        &ff,
        &[
            "-y",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=320x180:rate=25:duration=0.4",
            "-c:v",
            "mjpeg",
            "-f",
            "mov",
            mjpeg.to_str().unwrap(),
        ],
    );

    for (file, names) in [(&webm, None), (&text, None), (&mjpeg, Some("mjpeg"))] {
        match import_footage(&mut store, &ff, file, &roomy) {
            Err(PipelineError::Refused(message)) => {
                assert!(
                    message.contains("MP4 or MOV") && message.contains("H.264"),
                    "says what is accepted: {message}"
                );
                if let Some(codec) = names {
                    assert!(message.contains(codec), "names what it is: {message}");
                }
            }
            other => panic!("{} should be refused, got {other:?}", file.display()),
        }
    }
    assert_eq!(media_files(&dir), 0, "nothing was copied");
    assert!(list_footage(&store).unwrap().is_empty());
}

#[test]
fn a_file_larger_than_the_free_disk_is_refused_before_anything_is_copied() {
    let ff = ffmpeg();
    let (tmp, dir, mut store) = project();
    let file = tmp.path().join("talk.mp4");
    make_video(&ff, &file, "320x180", "25", "1", true);

    let tight = |_: &Path| Ok(1_000);
    match import_footage(&mut store, &ff, &file, &tight) {
        Err(PipelineError::Refused(message)) => {
            assert!(message.contains("disk"), "{message}");
        }
        other => panic!("should be refused, got {other:?}"),
    }
    assert_eq!(media_files(&dir), 0, "nothing was copied");
}

#[test]
fn the_same_file_twice_is_stored_once() {
    let ff = ffmpeg();
    let (tmp, dir, mut store) = project();
    let file = tmp.path().join("big.mp4");
    make_video(&ff, &file, "2560x1440", "25", "0.4", false);
    let copy = tmp.path().join("same bytes, other name.mp4");
    fs::copy(&file, &copy).unwrap();

    let first = import_footage(&mut store, &ff, &file, &roomy).unwrap();
    let second = import_footage(&mut store, &ff, &copy, &roomy).unwrap();
    assert_eq!(first.asset, second.asset);
    assert_eq!(first.proxy, second.proxy);
    assert_eq!(list_footage(&store).unwrap().len(), 1);
    assert_eq!(media_files(&dir), 2, "one copy and one proxy");
}

mod in_a_project {
    //! D2 at the project boundary: the spec names an imported video by its name.

    use std::sync::Arc;

    use topslate_jobs::{Caps, MemoryLedger, TokioPause};
    use topslate_pipeline::{Engine, Options, PipelineError, RunnerParts, import_footage};
    use topslate_providers::fake;
    use topslate_secrets::Redactor;
    use topslate_spec::{FootageSpec, VideoSpec};
    use topslate_store::ProjectStore;

    use super::{PROTO, ffmpeg, make_video, roomy};

    fn engine(dir: &std::path::Path) -> Engine {
        let data = topslate_data::load().unwrap();
        let providers = fake::priced(&ffmpeg(), &data.gemini);
        Engine::open(
            dir,
            providers,
            ffmpeg(),
            data,
            RunnerParts {
                caps: Caps::default(),
                ledger: Arc::new(MemoryLedger::default()),
                pause: Arc::new(TokioPause),
                redactor: Redactor::default(),
            },
        )
        .unwrap()
    }

    /// Rewrites the project's spec file with its second scene as a clip of `file`.
    fn use_footage(dir: &std::path::Path, file: &str) {
        let mut spec = VideoSpec::parse(PROTO).unwrap();
        spec.front.schema_version = "1.1.0".to_string();
        spec.front.scenes[1].duration_sec = 2.5;
        spec.front.scenes[1].footage = Some(FootageSpec {
            file: file.to_string(),
            in_sec: 0.5,
            out_sec: 3.0,
            reframe: Vec::new(),
        });
        std::fs::write(dir.join("video.spec.md"), spec.to_markdown()).unwrap();
    }

    #[tokio::test]
    async fn a_footage_scene_names_an_imported_video_and_costs_nothing_to_make() {
        let ff = ffmpeg();
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("p.topslate");
        let mut store = ProjectStore::create(&dir, &VideoSpec::parse(PROTO).unwrap()).unwrap();
        let file = tmp.path().join("talk.mp4");
        make_video(&ff, &file, "320x180", "25", "4", true);
        let imported = import_footage(&mut store, &ff, &file, &roomy).unwrap();
        drop(store);

        use_footage(&dir, "talk.mp4");
        let e = engine(&dir);
        e.sync_spec().unwrap();
        let project = ProjectStore::open(&dir).unwrap().project().clone();
        let footage = project.sequence.scenes[1].footage.clone().unwrap();
        assert_eq!(footage.asset, imported.asset);
        assert_eq!(footage.source_in.to_millis(), 500);
        assert_eq!(project.sequence.scenes[1].duration.to_millis(), 2_500);

        // Pictures, voices and timings for the three made scenes only.
        let counts: Vec<(String, u32)> = e
            .estimate(&Options::default())
            .unwrap()
            .lines
            .iter()
            .map(|l| (l.kind.as_str().to_string(), l.count))
            .collect();
        assert_eq!(
            counts,
            [
                ("image".into(), 3),
                ("speech".into(), 3),
                ("transcribe".into(), 3),
                ("music".into(), 1)
            ]
        );
    }

    #[tokio::test]
    async fn a_footage_scene_naming_a_file_not_imported_stops_the_edit() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("p.topslate");
        drop(ProjectStore::create(&dir, &VideoSpec::parse(PROTO).unwrap()).unwrap());
        use_footage(&dir, "holiday.mov");
        match engine(&dir).sync_spec() {
            Err(PipelineError::SpecInvalid(message)) => {
                assert!(
                    message.contains("scene_02")
                        && message.contains("holiday.mov")
                        && message.contains("topslate import"),
                    "{message}"
                );
            }
            other => panic!("expected the edit to be refused, got {other:?}"),
        }
        assert!(
            ProjectStore::open(&dir).unwrap().project().sequence.scenes[1]
                .footage
                .is_none()
        );
    }
}
