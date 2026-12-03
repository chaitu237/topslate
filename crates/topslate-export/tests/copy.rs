//! Cutting footage without drawing it again (D9), through the real helper.

use std::collections::{BTreeMap, HashMap};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use topslate_core::testing::seed_project;
use topslate_core::{AssetHash, Flicks, Footage, Fps, Project, SceneId, WordCue};
use topslate_export::{Cancel, ExportRequest, FileAudio, FootageFrames, export};
use topslate_media::Ffmpeg;
use topslate_render::{CpuCompositor, PictureSource, RenderError, RenderInputs};

fn ffmpeg() -> Ffmpeg {
    Ffmpeg::locate().unwrap_or_else(|e| panic!("{e}. Build it with: bash tools/ffmpeg/build.sh"))
}

struct NoPictures;
impl PictureSource for NoPictures {
    fn picture(
        &self,
        a: &AssetHash,
    ) -> Result<std::sync::Arc<topslate_media::Picture>, RenderError> {
        Err(RenderError::PictureUnavailable(a.clone(), "none".into()))
    }
}

/// The grey level of frame `n`: it steps by 4 so that it survives encoding, and repeats every
/// 50 frames, which is far more than the one frame a cut may be off by.
fn level(n: usize) -> u8 {
    16 + 4 * (n % 50) as u8
}

/// A 20 s, 24 fps video of flat grey frames numbered by `level`, a key frame every 2 s, with a
/// tone for sound. `size` is its width and height.
fn numbered_video(ff: &Ffmpeg, out: &Path, (w, h): (u32, u32)) {
    let mut encoder = ff
        .command()
        .args(["-y", "-f", "rawvideo", "-pix_fmt", "gray", "-s"])
        .arg(format!("{w}x{h}"))
        .args(["-framerate", "24", "-i", "pipe:0"])
        .args(["-f", "lavfi", "-i", "sine=frequency=440:duration=20"])
        .args(["-c:v", "h264_videotoolbox", "-b:v", "3000k", "-g", "48"])
        .args(["-force_key_frames", "expr:gte(t,n_forced*2)"])
        .args(["-pix_fmt", "yuv420p", "-c:a", "aac_at", "-shortest"])
        .arg(out)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let mut pipe = encoder.stdin.take().unwrap();
    for n in 0..480 {
        pipe.write_all(&vec![level(n); (w * h) as usize]).unwrap();
    }
    drop(pipe);
    assert!(encoder.wait().unwrap().success());
}

/// The grey level of every frame of a file's picture, in order (one byte each).
fn levels(ff: &Ffmpeg, file: &Path) -> Vec<u8> {
    let out = ff
        .command()
        .arg("-i")
        .arg(file)
        .args(["-vf", "scale=1:1,format=gray", "-f", "rawvideo", "-"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    out.stdout
}

/// The picture's bytes, without the container, so two files can be compared.
fn picture_bytes(ff: &Ffmpeg, file: &Path, from: Option<(f64, f64)>) -> Vec<u8> {
    let mut command = ff.command();
    if let Some((a, b)) = from {
        command.args(["-ss", &a.to_string(), "-to", &b.to_string()]);
    }
    let out = command
        .arg("-i")
        .arg(file)
        .args(["-an", "-c:v", "copy", "-f", "rawvideo", "-"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    out.stdout
}

struct Case {
    _tmp: tempfile::TempDir,
    src: PathBuf,
    project: Project,
    files: HashMap<AssetHash, PathBuf>,
    cues: BTreeMap<SceneId, Vec<WordCue>>,
    out: PathBuf,
    work: PathBuf,
    segments: PathBuf,
}

/// One scene that is `seconds` of the 640×360 video from `from_ms`.
fn case(from_ms: i64, length_ms: i64, size: (u32, u32)) -> Case {
    let ff = ffmpeg();
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("talk.mp4");
    numbered_video(&ff, &src, size);
    let asset = AssetHash::parse(&"a".repeat(64)).unwrap();
    let mut project = seed_project();
    project.fps = Fps::F24;
    project.sequence.scenes.truncate(1);
    let scene = &mut project.sequence.scenes[0];
    scene.duration = Flicks::from_millis(length_ms);
    scene.target_duration = scene.duration;
    scene.footage = Some(Footage {
        file: "talk.mp4".into(),
        asset: asset.clone(),
        source_in: Flicks::from_millis(from_ms),
        source_length: Flicks::from_millis(20_000),
        reframe: vec![],
    });
    let [out, work, segments] = ["renders", "work", "segments"].map(|d| {
        let p = tmp.path().join(d);
        std::fs::create_dir_all(&p).unwrap();
        p
    });
    Case {
        files: HashMap::from([(asset, src.clone())]),
        _tmp: tmp,
        src,
        project,
        cues: BTreeMap::new(),
        out,
        work,
        segments,
    }
}

fn run(c: &Case, copy: bool) -> topslate_export::ExportReport {
    let ff = ffmpeg();
    let data = topslate_data::load().unwrap();
    let files = c.files.clone();
    let audio = FileAudio::new(ff.clone(), move |h| files.get(h).cloned());
    let files = c.files.clone();
    let footage = FootageFrames::new(
        ff.clone(),
        Box::new(move |h: &AssetHash| files.get(h).cloned()),
    );
    let files = c.files.clone();
    let from = move |h: &AssetHash| files.get(h).cloned();
    export(
        &ff,
        &ExportRequest {
            inputs: RenderInputs {
                project: &c.project,
                cues: &c.cues,
                pictures: &NoPictures,
                footage: &footage,
            },
            compositor: &CpuCompositor::new(&data).unwrap(),
            audio: &audio,
            levels: &data.audio,
            preset: data.preset("draft-360").unwrap(),
            target_lufs: -14,
            max_caption_chars: 32,
            max_draw_threads: 4,
            out_dir: &c.out,
            base_name: "cut",
            work_dir: &c.work,
            segment_dir: &c.segments,
            cancel: &Cancel::new(),
            progress: &|_, _| {},
            copy_from: copy.then_some(&from),
        },
    )
    .unwrap()
}

#[test]
fn a_cut_between_key_frames_starts_on_the_right_frame_and_copies_most_of_the_picture() {
    let ff = ffmpeg();
    // 3.5 s to 9.0 s: the key frames are at 2, 4, 6 and 8 s.
    let c = case(3_500, 5_500, (640, 360));
    let report = run(&c, true);
    assert!(report.passed(), "{:?}", report.checks);
    let copy = report.copy.as_ref().expect("a copy was asked for");
    assert!(copy.copied, "{:?}", copy.reasons);
    // Only the 12 frames before the 4 s key frame are drawn again.
    assert_eq!((copy.reencoded_frames, copy.copied_frames), (12, 120));

    // Frame k of the cut is frame 84 + k of the source, seen the same way by the same decoder.
    let source_levels = levels(&ff, &c.src);
    let got = levels(&ff, &report.video);
    assert_eq!(got.len(), 132);
    for (k, g) in got.iter().enumerate() {
        let want = source_levels[84 + k];
        assert!(
            g.abs_diff(want) <= 3,
            "frame {k}: grey {g}, the source's frame {} is {want}",
            84 + k
        );
    }

    // The copied part is the source's own bytes: at least nine in ten of the 256-byte stretches of the source's
    // picture from 4 s to 9 s is found, as it was, in the new file. (The joiner may put a copy of
    // the stream's headers between packets, and each copy breaks the stretch it lands in: about one in 15 here.)
    let made = picture_bytes(&ff, &report.video, None);
    let source = picture_bytes(&ff, &c.src, Some((4.0 + 0.5 / 24.0, 9.0 - 0.5 / 24.0)));
    let chunks: Vec<&[u8; 256]> = source.as_chunks::<256>().0.iter().collect();
    let found = chunks
        .iter()
        .filter(|chunk| made.windows(256).any(|w| w == &chunk[..]))
        .count();
    assert!(
        found * 100 >= chunks.len() * 90,
        "{found} of {} stretches of the source are in the new file",
        chunks.len()
    );
    // And the new file is not much bigger than that plus the few frames drawn again.
    assert!(
        source.len() * 100 >= made.len() * 80,
        "{} of {}",
        source.len(),
        made.len()
    );
}

#[test]
fn a_clip_with_burned_in_captions_is_drawn_again_and_says_so() {
    let mut c = case(4_000, 4_000, (640, 360));
    c.cues.insert(
        c.project.sequence.scenes[0].id.clone(),
        vec![WordCue {
            word: "hello".into(),
            start: Flicks::ZERO,
            end: Flicks::from_millis(500),
        }],
    );
    let report = run(&c, true);
    assert!(report.passed(), "{:?}", report.checks);
    let copy = report.copy.as_ref().unwrap();
    assert!(!copy.copied);
    assert!(
        copy.reasons.iter().any(|r| r.contains("caption")),
        "{:?}",
        copy.reasons
    );
}

#[test]
fn a_video_of_another_size_is_drawn_again_and_says_so() {
    let c = case(4_000, 4_000, (320, 180));
    let report = run(&c, true);
    assert!(report.passed(), "{:?}", report.checks);
    let copy = report.copy.as_ref().unwrap();
    assert!(!copy.copied);
    assert!(
        copy.reasons.iter().any(|r| r.contains("320×180")),
        "{:?}",
        copy.reasons
    );
}

#[test]
fn without_a_copy_request_nothing_is_said_about_copying() {
    let c = case(4_000, 2_000, (640, 360));
    assert!(run(&c, false).copy.is_none());
}
