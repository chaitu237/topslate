#![allow(dead_code)]

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::Arc;

use topslate_core::testing::seed_project_with_media;
use topslate_core::{Aspect, AssetHash, Flicks, Project, SceneId, WordCue};
use topslate_media::Picture;
use topslate_render::{
    Compositor, CpuCompositor, Frame, FrameSize, PictureSource, RenderError, RenderInputs, Target,
};

pub const SLATE: [u8; 3] = [18, 22, 31];
pub const RED: [u8; 3] = [230, 30, 40];

/// A picture with a smooth background that never equals the slate colour and
/// a red square, a fifth of the shorter side wide, at its centre.
pub fn marked_picture(width: u32, height: u32) -> Picture {
    let half = width.min(height) / 10;
    let (cx, cy) = (width / 2, height / 2);
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let inside = x.abs_diff(cx) < half && y.abs_diff(cy) < half;
            let pixel = if inside {
                RED
            } else {
                [
                    (60 + x * 120 / width) as u8,
                    (90 + y * 120 / height) as u8,
                    if (x / 40 + y / 40) % 2 == 0 { 200 } else { 150 },
                ]
            };
            rgba.extend_from_slice(&[pixel[0], pixel[1], pixel[2], 255]);
        }
    }
    Picture {
        width,
        height,
        rgba,
    }
}

pub struct Pictures(pub HashMap<AssetHash, Arc<Picture>>);

impl PictureSource for Pictures {
    fn picture(&self, asset: &AssetHash) -> Result<Arc<Picture>, RenderError> {
        self.0.get(asset).cloned().ok_or_else(|| {
            RenderError::PictureUnavailable(asset.clone(), "not in the test set".into())
        })
    }
}

/// The seed project with the same picture behind every scene, and no
/// callouts, so that only the picture is drawn.
pub fn project_with(picture: Picture) -> (Project, Pictures) {
    let mut project = seed_project_with_media();
    for scene in &mut project.sequence.scenes {
        scene.callout = None;
    }
    let shared = Arc::new(picture);
    let pictures = project
        .sequence
        .scenes
        .iter()
        .filter_map(|s| s.picture.clone())
        .map(|hash| (hash, shared.clone()))
        .collect();
    (project, Pictures(pictures))
}

pub fn compositor() -> CpuCompositor {
    CpuCompositor::new(&topslate_data::load().unwrap()).unwrap()
}

pub fn landscape(width: u32, height: u32) -> Target {
    Target {
        size: FrameSize::new(width, height),
        aspect: Aspect::Landscape,
        guides: false,
    }
}

pub fn vertical(width: u32, height: u32) -> Target {
    Target {
        size: FrameSize::new(width, height),
        aspect: Aspect::Vertical,
        guides: false,
    }
}

pub fn render(project: &Project, pictures: &Pictures, at: Flicks, target: &Target) -> Frame {
    render_with(project, pictures, &BTreeMap::new(), at, target)
}

pub fn render_with(
    project: &Project,
    pictures: &Pictures,
    cues: &BTreeMap<SceneId, Vec<WordCue>>,
    at: Flicks,
    target: &Target,
) -> Frame {
    let inputs = RenderInputs {
        project,
        cues,
        pictures,
        footage: &topslate_render::NoFootage,
    };
    compositor().frame(&inputs, at, target).unwrap()
}

pub fn pixels(frame: &Frame) -> impl Iterator<Item = [u8; 3]> + '_ {
    frame
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| [p[0], p[1], p[2]])
}

pub fn close(a: [u8; 3], b: [u8; 3], within: u8) -> bool {
    a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= within)
}

pub fn count(frame: &Frame, colour: [u8; 3], within: u8) -> usize {
    pixels(frame).filter(|p| close(*p, colour, within)).count()
}

/// The centre of mass of pixels close to `colour`, in frame coordinates.
pub fn centre_of(frame: &Frame, colour: [u8; 3], within: u8) -> (f64, f64) {
    let width = frame.size.width as usize;
    let (mut sx, mut sy, mut n) = (0.0, 0.0, 0.0);
    for (i, pixel) in pixels(frame).enumerate() {
        if close(pixel, colour, within) {
            sx += (i % width) as f64;
            sy += (i / width) as f64;
            n += 1.0;
        }
    }
    assert!(n > 0.0, "the colour does not appear in the frame");
    (sx / n, sy / n)
}

/// Compares a frame with the stored picture of what it should look like.
/// At most one pixel in a thousand may differ by more than 2 in any channel.
/// Run with `TOPSLATE_BLESS=1` to store the frame as the new reference, then
/// look at the file before committing it.
pub fn assert_matches_reference(name: &str, frame: &Frame) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/reference")
        .join(format!("{name}.png"));
    let (width, height) = (frame.size.width, frame.size.height);
    if std::env::var_os("TOPSLATE_BLESS").is_some() {
        let mut pixmap = tiny_skia::Pixmap::new(width, height).unwrap();
        pixmap.data_mut().copy_from_slice(&frame.rgba);
        pixmap.save_png(&path).unwrap();
        return;
    }
    let reference = tiny_skia::Pixmap::load_png(&path).unwrap_or_else(|e| {
        panic!(
            "no reference picture {}: {e}. Run once with TOPSLATE_BLESS=1.",
            path.display()
        )
    });
    assert_eq!(
        (reference.width(), reference.height()),
        (width, height),
        "{name}: size"
    );
    let differing = reference
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .zip(frame.rgba.as_chunks::<4>().0)
        .filter(|(a, b)| a.iter().zip(*b).any(|(x, y)| x.abs_diff(*y) > 2))
        .count();
    let allowed = (width * height) as usize / 1000;
    assert!(
        differing <= allowed,
        "{name}: {differing} pixels differ from the reference; {allowed} allowed"
    );
}

/// A picture of one flat colour.
pub fn flat(width: u32, height: u32, colour: [u8; 3]) -> Picture {
    Picture {
        width,
        height,
        rgba: [colour[0], colour[1], colour[2], 255].repeat((width * height) as usize),
    }
}

/// Words spoken one after another from the start of a scene.
pub fn cues(words: &[&str], each_ms: i64) -> Vec<WordCue> {
    words
        .iter()
        .enumerate()
        .map(|(i, word)| WordCue {
            word: word.to_string(),
            start: Flicks::from_millis(i as i64 * each_ms),
            end: Flicks::from_millis((i as i64 + 1) * each_ms),
        })
        .collect()
}

/// The smallest rectangle holding every pixel that differs between two
/// frames: (left, top, right, bottom), right and bottom exclusive.
pub fn changed_area(a: &Frame, b: &Frame) -> Option<(u32, u32, u32, u32)> {
    let width = a.size.width;
    let mut area: Option<(u32, u32, u32, u32)> = None;
    for (i, (p, q)) in pixels(a).zip(pixels(b)).enumerate() {
        if !close(p, q, 2) {
            let (x, y) = (i as u32 % width, i as u32 / width);
            area = Some(match area {
                None => (x, y, x + 1, y + 1),
                Some((l, t, r, bt)) => (l.min(x), t.min(y), r.max(x + 1), bt.max(y + 1)),
            });
        }
    }
    area
}
