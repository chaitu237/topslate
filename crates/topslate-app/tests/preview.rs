//! The preview feeder (E1a), through the real frame function and the real media helper.

use std::collections::{BTreeMap, HashMap};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;

use topslate_app::{Preview, PreviewSize};
use topslate_core::testing::{seed_project, seed_project_with_media};
use topslate_core::{Aspect, AssetHash, Flicks, Footage, Fps, Project, SceneId, WordCue};
use topslate_export::FootageFrames;
use topslate_media::{Ffmpeg, Picture};
use topslate_render::{
    Compositor, CpuCompositor, FrameSize, NoFootage, PictureSource, RenderError, RenderInputs,
    Target,
};

struct Pictures(HashMap<AssetHash, Arc<Picture>>);

impl PictureSource for Pictures {
    fn picture(&self, asset: &AssetHash) -> Result<Arc<Picture>, RenderError> {
        self.0
            .get(asset)
            .cloned()
            .ok_or_else(|| RenderError::PictureUnavailable(asset.clone(), "missing".into()))
    }
}

/// The seed project with a flat colour for each scene's picture.
fn seed() -> (Project, Pictures) {
    let project = seed_project_with_media();
    let mut pictures = HashMap::new();
    for (i, scene) in project.sequence.scenes.iter().enumerate() {
        pictures.insert(
            scene.picture.clone().unwrap(),
            Arc::new(Picture {
                width: 320,
                height: 180,
                rgba: [60 + 40 * i as u8, 90, 160, 255].repeat(320 * 180),
            }),
        );
    }
    (project, Pictures(pictures))
}

fn compositor() -> CpuCompositor {
    CpuCompositor::new(&topslate_data::load().unwrap()).unwrap()
}

#[test]
fn a_preview_frame_is_the_exports_frame_at_the_previews_size() {
    let (project, pictures) = seed();
    let cues = BTreeMap::new();
    let c = compositor();
    let inputs = || RenderInputs {
        project: &project,
        cues: &cues,
        pictures: &pictures,
        footage: &NoFootage,
    };
    let preview = Preview::new(&c, inputs(), false);
    assert_eq!(preview.size(), FrameSize::new(960, 540));
    let target = Target {
        size: FrameSize::new(960, 540),
        aspect: Aspect::Landscape,
        guides: false,
    };
    for at in [0, 2_600, 6_000, 12_500, 24_000] {
        let at = Flicks::from_millis(at);
        let shown = preview.frame_at(at).unwrap();
        let written = c.frame(&inputs(), at, &target).unwrap();
        assert!(
            shown == written,
            "the preview differs from the export at {at:?}"
        );
    }
}

#[test]
fn a_time_outside_the_project_gives_the_first_or_the_last_frame() {
    let (project, pictures) = seed();
    let cues = BTreeMap::new();
    let c = compositor();
    let preview = Preview::new(
        &c,
        RenderInputs {
            project: &project,
            cues: &cues,
            pictures: &pictures,
            footage: &NoFootage,
        },
        false,
    );
    let end = project.sequence.total_duration();
    assert!(
        preview.frame_at(Flicks(-5_000_000_000)).unwrap()
            == preview.frame_at(Flicks::ZERO).unwrap()
    );
    let last = preview.frame_at(Flicks(end.0 - 1)).unwrap();
    assert!(preview.frame_at(end).unwrap() == last);
    assert!(preview.frame_at(Flicks(end.0 + 99_000_000_000)).unwrap() == last);
}

#[test]
fn playing_hands_over_every_frame_in_order_each_the_one_drawn_for_its_time() {
    let (project, pictures) = seed();
    let cues = BTreeMap::new();
    let c = compositor();
    let preview = Preview::new(
        &c,
        RenderInputs {
            project: &project,
            cues: &cues,
            pictures: &pictures,
            footage: &NoFootage,
        },
        false,
    );
    // Half a second from just before the first scene change, on four threads.
    let from = Flicks::from_millis(5_800);
    let to = Flicks::from_millis(6_300);
    let mut seen = Vec::new();
    let played = preview
        .play(from, to, 4, |index, frame| seen.push((index, frame)))
        .unwrap();
    assert_eq!(played.frames, 12);
    assert_eq!(
        seen.iter().map(|(i, _)| *i).collect::<Vec<_>>(),
        (0..12).collect::<Vec<_>>()
    );
    let step = Flicks::from_frames(1, project.fps);
    for (index, frame) in &seen {
        let at = Flicks(from.0 + *index as i64 * step.0);
        assert!(*frame == preview.frame_at(at).unwrap(), "frame {index}");
    }
    assert!(played.slowest_ms > 0.0 && played.rate() > 0.0);
}

#[test]
fn the_safe_zone_guides_show_only_when_asked_for() {
    let (project, pictures) = seed();
    let cues = BTreeMap::new();
    let c = compositor();
    let make = |guides| {
        Preview::new(
            &c,
            RenderInputs {
                project: &project,
                cues: &cues,
                pictures: &pictures,
                footage: &NoFootage,
            },
            guides,
        )
    };
    let at = Flicks::from_millis(1_000);
    assert!(make(false).frame_at(at).unwrap() != make(true).frame_at(at).unwrap());
}

#[test]
fn a_vertical_project_previews_upright() {
    let mut project = seed_project();
    project.aspect = Aspect::Vertical;
    assert_eq!(PreviewSize::of(project.aspect), FrameSize::new(540, 960));
}

// --- footage: scrubbing lands on the right frame -------------------------------------------------

fn ffmpeg() -> Ffmpeg {
    Ffmpeg::locate().unwrap_or_else(|e| panic!("{e}. Build it with: bash tools/ffmpeg/build.sh"))
}

/// The grey of frame `n`: steps of 4 so it survives encoding, repeating every 50 frames.
fn level(n: usize) -> u8 {
    16 + 4 * (n % 50) as u8
}

/// A 10 s, 24 fps, 320×180 video of flat grey frames numbered by `level`, a key frame every 2 s.
fn numbered_video(ff: &Ffmpeg, out: &Path) {
    let mut encoder = ff
        .command()
        .args(["-y", "-f", "rawvideo", "-pix_fmt", "gray", "-s", "320x180"])
        .args(["-framerate", "24", "-i", "pipe:0"])
        .args(["-c:v", "h264_videotoolbox", "-b:v", "2000k", "-g", "48"])
        .args([
            "-force_key_frames",
            "expr:gte(t,n_forced*2)",
            "-pix_fmt",
            "yuv420p",
        ])
        .arg(out)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let mut pipe = encoder.stdin.take().unwrap();
    for n in 0..240 {
        pipe.write_all(&vec![level(n); 320 * 180]).unwrap();
    }
    drop(pipe);
    assert!(encoder.wait().unwrap().success());
}

#[test]
fn scrubbing_footage_to_any_time_shows_that_frame_and_the_worst_wait_is_recorded() {
    let ff = ffmpeg();
    let tmp = tempfile::tempdir().unwrap();
    let video = tmp.path().join("talk.mp4");
    numbered_video(&ff, &video);
    let asset = AssetHash::parse(&"b".repeat(64)).unwrap();
    let mut project = seed_project();
    project.fps = Fps::F24;
    project.sequence.scenes.truncate(1);
    let scene = &mut project.sequence.scenes[0];
    scene.duration = Flicks::from_millis(8_000);
    scene.target_duration = scene.duration;
    scene.footage = Some(Footage {
        file: "talk.mp4".into(),
        asset: asset.clone(),
        source_in: Flicks::from_millis(1_000),
        source_length: Flicks::from_millis(10_000),
        reframe: vec![],
    });
    let files: HashMap<AssetHash, PathBuf> = HashMap::from([(asset, video)]);
    let footage = FootageFrames::new(
        ff.clone(),
        Box::new(move |h: &AssetHash| files.get(h).cloned()),
    );
    let cues: BTreeMap<SceneId, Vec<WordCue>> = BTreeMap::new();
    let pictures = Pictures(HashMap::new());
    let c = compositor();
    let preview = Preview::new(
        &c,
        RenderInputs {
            project: &project,
            cues: &cues,
            pictures: &pictures,
            footage: &footage,
        },
        false,
    );
    let grey = |frame: &topslate_render::Frame| {
        // The middle of the frame is flat video: one pixel's green.
        let w = frame.size.width as usize;
        frame.rgba[((frame.size.height as usize / 2) * w + w / 2) * 4 + 1]
    };
    // The reference is the preview's own sequential playback of the clip (one decode running
    // forward, the way a player reads it), so the conversion to screen colours is the same. The
    // numbered levels must also be recognisably in order, or the reference proves nothing.
    let mut sequential = Vec::new();
    preview
        .play(Flicks::ZERO, Flicks::from_millis(8_000), 2, |_, frame| {
            sequential.push(grey(&frame))
        })
        .unwrap();
    assert_eq!(sequential.len(), 192);
    let step = |a: u8, b: u8| i16::from(b) - i16::from(a);
    assert!(
        sequential
            .windows(2)
            .filter(|w| (3..=7).contains(&step(w[0], w[1])))
            .count()
            > 150,
        "the levels do not step by one frame each: {:?}",
        &sequential[..12]
    );
    let mut worst = std::time::Duration::ZERO;
    // Forward, backward, far ahead: the order a person scrubs in, on exact frames (a player asks
    // for frames, not for times between them). Frame k of the clip is at 24 frames a second.
    for k in [96_usize, 12, 180, 48, 144, 2, 97, 191] {
        let started = std::time::Instant::now();
        let frame = preview
            .frame_at(Flicks::from_frames(k as i64, Fps::F24))
            .unwrap();
        worst = worst.max(started.elapsed());
        let (seen, wanted) = (grey(&frame), sequential[k]);
        assert!(
            seen.abs_diff(wanted) <= 2,
            "at frame {k} the preview shows grey {seen}; played in order it shows {wanted}"
        );
    }
    eprintln!("worst scrub wait: {:.0} ms", worst.as_secs_f64() * 1000.0);
}
