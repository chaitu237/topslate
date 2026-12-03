//! The helper process, against the real shippable FFmpeg build.

use std::fs;
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use topslate_core::Flicks;
use topslate_media::{Ffmpeg, Limits, MediaError, MediaKind};

/// The helper the tests run against. A missing helper is a failure, never a skip.
fn ffmpeg() -> Ffmpeg {
    Ffmpeg::locate().unwrap_or_else(|e| panic!("{e}. Build it with: bash tools/ffmpeg/build.sh"))
}

/// A folder holding stand-in `ffmpeg` and `ffprobe` shell scripts.
fn fake_helper(dir: &Path, script: &str) -> PathBuf {
    let bin = dir.join("fake-bin");
    fs::create_dir_all(&bin).unwrap();
    for name in ["ffmpeg", "ffprobe"] {
        let path = bin.join(name);
        fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    bin
}

#[test]
fn probes_a_picture_a_tone_and_rejects_what_is_not_media() {
    let ff = ffmpeg();
    let tmp = tempfile::tempdir().unwrap();

    let picture = tmp.path().join("card.png");
    ff.test_picture(&picture, 641, 359).unwrap();
    let probe = ff.probe(&picture).unwrap();
    assert_eq!(probe.kind, MediaKind::Still);
    assert_eq!((probe.width, probe.height), (Some(641), Some(359)));
    assert_eq!(probe.codec, "png");

    let tone = tmp.path().join("tone.wav");
    ff.test_tone(&tone, Flicks::from_millis(2_000), 440)
        .unwrap();
    let probe = ff.probe(&tone).unwrap();
    assert_eq!(probe.kind, MediaKind::Audio);
    let length = probe.duration.unwrap().to_millis();
    assert!((1_999..=2_001).contains(&length), "{length} ms");
    assert_eq!(probe.sample_rate, Some(48_000));
    assert!(probe.width.is_none());

    // A web page saved under a picture's name.
    let page = tmp.path().join("page.png");
    fs::write(&page, "<html><body>Service unavailable</body></html>").unwrap();
    assert!(matches!(ff.probe(&page), Err(MediaError::NotMedia(_))));

    // An empty file.
    let empty = tmp.path().join("empty.wav");
    fs::write(&empty, b"").unwrap();
    assert!(matches!(ff.probe(&empty), Err(MediaError::NotMedia(_))));

    // A picture cut off part-way through.
    let bytes = fs::read(&picture).unwrap();
    let cut = tmp.path().join("cut.png");
    fs::write(&cut, &bytes[..bytes.len() / 3]).unwrap();
    assert!(matches!(ff.probe(&cut), Err(MediaError::NotMedia(_))));

    assert!(matches!(
        ff.probe(&tmp.path().join("missing.png")),
        Err(MediaError::Io(_))
    ));
}

#[test]
fn a_file_is_recognised_by_its_contents_not_its_name() {
    let ff = ffmpeg();
    let tmp = tempfile::tempdir().unwrap();
    let picture = tmp.path().join("card.png");
    ff.test_picture(&picture, 320, 180).unwrap();
    // Stored media has no extension at all, and a wrong one must not matter.
    let bare = tmp.path().join("4f2a9c");
    let wrong = tmp.path().join("really-a-picture.wav");
    fs::copy(&picture, &bare).unwrap();
    fs::copy(&picture, &wrong).unwrap();
    assert_eq!(ff.probe(&bare).unwrap().kind, MediaKind::Still);
    assert_eq!(ff.probe(&wrong).unwrap().kind, MediaKind::Still);
    assert_eq!(ff.decode_still(&bare, 4_000).unwrap().width, 320);
}

#[test]
fn a_still_is_decoded_and_scaled_down_never_up() {
    let ff = ffmpeg();
    let tmp = tempfile::tempdir().unwrap();
    let big = tmp.path().join("big.png");
    ff.test_picture(&big, 2_000, 1_000).unwrap();
    let picture = ff.decode_still(&big, 1_000).unwrap();
    assert_eq!((picture.width, picture.height), (1_000, 500));
    assert_eq!(picture.rgba.len(), 1_000 * 500 * 4);
    assert!(
        picture
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .all(|px| px[3] == 255),
        "opaque"
    );
    assert!(
        picture
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .any(|px| px[0] != px[1]),
        "has colour"
    );

    let small = tmp.path().join("small.png");
    ff.test_picture(&small, 100, 50).unwrap();
    let picture = ff.decode_still(&small, 1_000).unwrap();
    assert_eq!((picture.width, picture.height), (100, 50));

    let tone = tmp.path().join("tone.wav");
    ff.test_tone(&tone, Flicks::from_millis(500), 440).unwrap();
    assert!(matches!(
        ff.decode_still(&tone, 1_000),
        Err(MediaError::NotMedia(_))
    ));
}

#[test]
fn audio_is_streamed_as_48k_stereo_float() {
    let ff = ffmpeg();
    let tmp = tempfile::tempdir().unwrap();
    let tone = tmp.path().join("tone.wav");
    ff.test_tone(&tone, Flicks::from_millis(1_000), 440)
        .unwrap();
    let mut bytes = Vec::new();
    ff.decode_audio(&tone)
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    let frames = bytes.len() / 8;
    assert!((47_990..=48_010).contains(&frames), "{frames} frames");
    assert_eq!(bytes.len() % 8, 0);
    let peak = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b).abs())
        .fold(0.0_f32, f32::max);
    assert!(peak > 0.05 && peak <= 1.0, "peak {peak}");

    let picture = tmp.path().join("card.png");
    ff.test_picture(&picture, 64, 64).unwrap();
    assert!(matches!(
        ff.decode_audio(&picture),
        Err(MediaError::NotMedia(_))
    ));
}

#[test]
fn paths_with_spaces_and_non_ascii_work() {
    let ff = ffmpeg();
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("प्रकल्प one");
    fs::create_dir(&dir).unwrap();
    let tone = dir.join("ध्वनी file.wav");
    ff.test_tone(&tone, Flicks::from_millis(300), 220).unwrap();
    assert_eq!(ff.probe(&tone).unwrap().kind, MediaKind::Audio);
    let picture = dir.join("चित्र 'quoted' $HOME.png");
    ff.test_picture(&picture, 64, 36).unwrap();
    assert_eq!(ff.decode_still(&picture, 64).unwrap().width, 64);
}

#[test]
fn a_helper_that_never_answers_is_killed() {
    let tmp = tempfile::tempdir().unwrap();
    let bin = fake_helper(tmp.path(), "exec sleep 60");
    let limits = Limits {
        probe: Duration::from_millis(200),
        ..Limits::default()
    };
    let started = Instant::now();
    assert!(matches!(
        Ffmpeg::at(&bin, limits),
        Err(MediaError::TimedOut(_))
    ));
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "{:?}",
        started.elapsed()
    );
}

#[test]
fn a_gpl_or_nonfree_helper_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    for flag in ["--enable-gpl", "--enable-nonfree"] {
        let bin = fake_helper(
            tmp.path(),
            &format!(
                "echo '  configuration:'; echo '    --enable-videotoolbox'; echo '    {flag}'"
            ),
        );
        assert!(matches!(
            Ffmpeg::at(&bin, Limits::default()),
            Err(MediaError::HelperNotShippable(_))
        ));
    }
    assert!(matches!(
        Ffmpeg::at(&tmp.path().join("nowhere"), Limits::default()),
        Err(MediaError::HelperMissing(_))
    ));
}

#[test]
fn a_file_over_the_size_limit_is_refused_before_the_helper_starts() {
    let real = ffmpeg();
    let tmp = tempfile::tempdir().unwrap();
    let picture = tmp.path().join("card.png");
    real.test_picture(&picture, 320, 180).unwrap();
    let size = fs::metadata(&picture).unwrap().len();

    let strict = Ffmpeg::at(
        real.dir(),
        Limits {
            max_file_bytes: size - 1,
            ..Limits::default()
        },
    )
    .unwrap();
    assert!(matches!(
        strict.probe(&picture),
        Err(MediaError::TooLarge(_))
    ));

    let few_pixels = Ffmpeg::at(
        real.dir(),
        Limits {
            max_pixels: 320 * 180 - 1,
            ..Limits::default()
        },
    )
    .unwrap();
    assert!(matches!(
        few_pixels.probe(&picture),
        Err(MediaError::TooLarge(_))
    ));
}

#[test]
fn a_helper_that_stops_answering_is_cut_off_at_the_time_limit() {
    let real = ffmpeg();
    let tmp = tempfile::tempdir().unwrap();
    let tone = tmp.path().join("tone.wav");
    real.test_tone(&tone, Flicks::from_millis(500), 440)
        .unwrap();

    // Describing the file works as usual; decoding the sound hangs without printing anything.
    let bin = tmp.path().join("hang-bin");
    fs::create_dir(&bin).unwrap();
    std::os::unix::fs::symlink(real.dir().join("ffprobe"), bin.join("ffprobe")).unwrap();
    let script = format!(
        "#!/bin/sh\ncase \"$*\" in *f32le*) exec sleep 30;; *) exec '{}' \"$@\";; esac\n",
        real.dir().join("ffmpeg").display()
    );
    fs::write(bin.join("ffmpeg"), script).unwrap();
    fs::set_permissions(bin.join("ffmpeg"), fs::Permissions::from_mode(0o755)).unwrap();
    let limits = Limits {
        audio: Duration::from_secs(1),
        ..Limits::default()
    };
    let hung = Ffmpeg::at(&bin, limits).unwrap();

    let started = Instant::now();
    let mut stream = hung.decode_audio(&tone).unwrap();
    let mut buffer = [0u8; 4_096];
    let result = stream.read(&mut buffer);
    let waited = started.elapsed();
    assert!(
        matches!(&result, Err(e) if e.kind() == std::io::ErrorKind::TimedOut),
        "{result:?}"
    );
    assert!(
        waited < Duration::from_secs(4),
        "a 1 second limit held the caller for {waited:?}"
    );
}

#[test]
fn a_decoded_picture_holds_no_spare_room() {
    // Measured in a real render: reading the helper's output into a buffer that grew by doubling
    // left each decoded picture up to twice its size, and freed a chain of large blocks on the way.
    let ff = ffmpeg();
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("wide.png");
    ff.test_picture(&file, 1_000, 562).unwrap();
    let picture = ff.decode_still(&file, 4_000).unwrap();
    let (length, capacity) = (picture.rgba.len(), picture.rgba.capacity());
    assert_eq!(length, 1_000 * 562 * 4);
    assert!(
        capacity * 100 <= length * 101,
        "{capacity} bytes reserved for {length} used"
    );
}
