//! The compositor that draws on the processor.

use tiny_skia::{
    Color, FilterQuality, IntSize, Paint, Pattern, Pixmap, PixmapRef, Rect, SpreadMode, Transform,
};
use topslate_core::{Aspect, Flicks};
use topslate_data::{CameraTable, CaptionStyle, Data};

use crate::callout::draw_callout;
use crate::captions::draw_caption;
use crate::geometry::{place, view_at};
use crate::paint::shade;
use crate::text::Fonts;
use crate::{Compositor, Frame, RenderError, RenderInputs, Target};

/// What a scene shows before it has a picture.
const SLATE: [u8; 3] = [18, 22, 31];

pub struct CpuCompositor {
    cameras: CameraTable,
    style: CaptionStyle,
    fonts: Fonts,
}

impl CpuCompositor {
    pub fn new(data: &Data) -> Result<CpuCompositor, RenderError> {
        let fonts = Fonts::bundled();
        if !fonts.has_family(&data.captions.family) {
            return Err(RenderError::Font(format!(
                "the caption font `{}` is not bundled",
                data.captions.family
            )));
        }
        Ok(CpuCompositor {
            cameras: data.cameras.clone(),
            style: data.captions.clone(),
            fonts,
        })
    }

    /// The fonts captions are drawn with.
    pub fn fonts(&self) -> &Fonts {
        &self.fonts
    }
}

impl CpuCompositor {
    /// Draws a frame on `canvas`, which is painted over completely before anything is drawn on it.
    fn paint(
        &self,
        inputs: &RenderInputs<'_>,
        at: Flicks,
        target: &Target,
        mut canvas: Pixmap,
    ) -> Result<Frame, RenderError> {
        let sequence = &inputs.project.sequence;
        if at < Flicks::ZERO || at >= sequence.total_duration() {
            return Err(RenderError::OutOfRange);
        }
        let (index, offset) = sequence.scene_at(at).ok_or(RenderError::OutOfRange)?;
        let scene = &sequence.scenes[index];
        let (width, height) = (target.size.width, target.size.height);

        canvas.fill(Color::from_rgba8(SLATE[0], SLATE[1], SLATE[2], 255));

        // A clip of the creator's own video shows its own frame, still in the
        // frame: no camera move. Any other scene shows its picture.
        let shown = match &scene.footage {
            Some(footage) => Some((
                &footage.asset,
                inputs.footage.frame(
                    &footage.asset,
                    footage.source_in + offset,
                    inputs.project.fps,
                    target.size,
                )?,
                true,
            )),
            None => match &scene.picture {
                Some(hash) => Some((hash, inputs.pictures.picture(hash)?, false)),
                None => None,
            },
        };
        if let Some((hash, picture, still)) = shown {
            let source = PixmapRef::from_bytes(&picture.rgba, picture.width, picture.height)
                .ok_or_else(|| {
                    RenderError::PictureUnavailable(
                        hash.clone(),
                        "its size and its data disagree".to_string(),
                    )
                })?;
            // Drawing only: the position within the scene as a fraction.
            let progress = offset.0 as f64 / scene.duration.0.max(1) as f64;
            let view = if still {
                // Where the frame is narrower than the video, the window sits where the
                // clip's keys put it; the placement keeps it inside the picture.
                topslate_data::View {
                    scale: 1.0,
                    x: scene
                        .footage
                        .as_ref()
                        .and_then(|f| topslate_core::reframe::x_at(&f.reframe, offset))
                        .unwrap_or(0.5),
                    y: 0.5,
                }
            } else {
                view_at(self.cameras.get(&scene.camera_rig), progress)
            };
            let placed = place((picture.width, picture.height), (width, height), view);
            // The whole frame is painted with the picture as a pattern whose
            // edge pixels repeat outwards, so rounding can never leave a
            // sliver of background at an edge.
            let paint = Paint {
                shader: Pattern::new(
                    source,
                    SpreadMode::Pad,
                    FilterQuality::Bilinear,
                    1.0,
                    Transform::from_row(placed.scale, 0.0, 0.0, placed.scale, placed.dx, placed.dy),
                ),
                anti_alias: false,
                ..Paint::default()
            };
            let everything = Rect::from_xywh(0.0, 0.0, width as f32, height as f32)
                .ok_or(RenderError::OutOfRange)?;
            canvas.fill_rect(everything, &paint, Transform::identity(), None);
        }

        let zone = match target.aspect {
            Aspect::Landscape => &self.style.landscape,
            Aspect::Vertical => &self.style.vertical,
        };
        if let Some(callout) = &scene.callout {
            draw_callout(&mut canvas, &self.fonts, &self.style, zone, callout, offset)?;
        }
        if let Some(cues) = inputs.cues.get(&scene.id) {
            draw_caption(&mut canvas, &self.fonts, &self.style, zone, cues, offset)?;
        }
        if target.guides {
            let (w, h) = (width as f32, height as f32);
            let (l, r) = (w * zone.side, w * (1.0 - zone.side));
            let (t, b) = (h * zone.top, h * (1.0 - zone.bottom));
            let colour = [80, 220, 255];
            for edge in [
                (l, t, r, t + 1.0),
                (l, b - 1.0, r, b),
                (l, t, l + 1.0, b),
                (r - 1.0, t, r, b),
            ] {
                shade(&mut canvas, edge, colour, 0.7);
            }
        }

        Ok(Frame {
            size: target.size,
            rgba: canvas.take(),
        })
    }
}

impl Compositor for CpuCompositor {
    fn fingerprint(&self) -> String {
        format!(
            "cpu {} {:?} {:?}",
            crate::COMPOSITOR_VERSION,
            self.cameras,
            self.style
        )
    }

    fn frame(
        &self,
        inputs: &RenderInputs<'_>,
        at: Flicks,
        target: &Target,
    ) -> Result<Frame, RenderError> {
        let canvas =
            Pixmap::new(target.size.width, target.size.height).ok_or(RenderError::OutOfRange)?;
        self.paint(inputs, at, target, canvas)
    }

    fn frame_into(
        &self,
        inputs: &RenderInputs<'_>,
        at: Flicks,
        target: &Target,
        mut buffer: Vec<u8>,
    ) -> Result<Frame, RenderError> {
        let (width, height) = (target.size.width, target.size.height);
        buffer.resize(width as usize * height as usize * 4, 0);
        let size = IntSize::from_wh(width, height).ok_or(RenderError::OutOfRange)?;
        let canvas = Pixmap::from_vec(buffer, size).ok_or(RenderError::OutOfRange)?;
        self.paint(inputs, at, target, canvas)
    }
}
