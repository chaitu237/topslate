//! Low-level drawing onto an opaque frame.

use tiny_skia::Pixmap;

use crate::text::Laid;

/// Blends a colour over a rectangle. `alpha` from 0 to 1.
pub(crate) fn shade(canvas: &mut Pixmap, rect: (f32, f32, f32, f32), rgb: [u8; 3], alpha: f32) {
    let (w, h) = (canvas.width() as i32, canvas.height() as i32);
    let x0 = (rect.0.round() as i32).clamp(0, w);
    let y0 = (rect.1.round() as i32).clamp(0, h);
    let x1 = (rect.2.round() as i32).clamp(0, w);
    let y1 = (rect.3.round() as i32).clamp(0, h);
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u32;
    let data = canvas.data_mut();
    for y in y0..y1 {
        for x in x0..x1 {
            blend(data, ((y * w + x) * 4) as usize, rgb, a);
        }
    }
}

/// Draws laid-out text with its top-left corner at `(x, y)`.
pub(crate) fn draw_text(canvas: &mut Pixmap, laid: &Laid, x: i32, y: i32, opacity: f32) {
    let (w, h) = (canvas.width() as i32, canvas.height() as i32);
    let scale = opacity.clamp(0.0, 1.0);
    let data = canvas.data_mut();
    for ink in &laid.ink {
        let (px, py) = (ink.x + x, ink.y + y);
        if px < 0 || py < 0 || px >= w || py >= h {
            continue;
        }
        let a = (f32::from(ink.alpha) * scale).round() as u32;
        blend(data, ((py * w + px) * 4) as usize, ink.rgb, a);
    }
}

fn blend(data: &mut [u8], at: usize, rgb: [u8; 3], alpha: u32) {
    if alpha == 0 {
        return;
    }
    for (channel, value) in data[at..at + 3].iter_mut().zip(rgb) {
        let (dst, src) = (u32::from(*channel), u32::from(value));
        *channel = ((src * alpha + dst * (255 - alpha) + 127) / 255) as u8;
    }
    data[at + 3] = 255;
}

/// The colour at a pixel.
pub(crate) fn at(canvas: &Pixmap, x: u32, y: u32) -> [u8; 3] {
    let i = ((y * canvas.width() + x) * 4) as usize;
    let d = canvas.data();
    [d[i], d[i + 1], d[i + 2]]
}
