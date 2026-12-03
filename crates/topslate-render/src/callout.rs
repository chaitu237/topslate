//! The data callout: a card with one fact, near the top of the frame.

use tiny_skia::Pixmap;
use topslate_core::Flicks;
use topslate_data::{CaptionStyle, SafeZone};

use crate::RenderError;
use crate::paint::{draw_text, shade};
use crate::text::{Fonts, Span, drawable};

const FADE_IN: Flicks = Flicks::from_millis(500);
const CARD_ALPHA: f32 = 0.66;

pub(crate) fn draw_callout(
    canvas: &mut Pixmap,
    fonts: &Fonts,
    style: &CaptionStyle,
    zone: &SafeZone,
    text: &str,
    offset: Flicks,
) -> Result<(), RenderError> {
    let text = drawable(text, fonts);
    let text = text.trim();
    let shown = (offset.0 as f64 / FADE_IN.0 as f64).clamp(0.0, 1.0) as f32;
    if text.is_empty() || shown <= 0.0 {
        return Ok(());
    }
    let (w, h) = (canvas.width() as f32, canvas.height() as f32);
    let size = style.callout_size * w.min(h);
    let padding = (size * 0.45).round();
    let width = w * (1.0 - 2.0 * zone.side) - 2.0 * padding;
    let spans = [Span {
        text,
        rgb: style.highlight,
    }];
    let laid = fonts.lay_out(&spans, &style.family, style.weight, size, Some(width))?;
    if laid.ink.is_empty() {
        return Ok(());
    }
    let left = w * zone.side;
    let top = h * zone.top;
    // Text is centred within the wrap width; move it so it starts at the card's edge.
    let x = (left + padding).round() as i32 - laid.left;
    let y = (top + padding).round() as i32;
    let card = (
        left,
        top,
        left + (laid.right - laid.left) as f32 + 2.0 * padding,
        top + laid.height + 2.0 * padding,
    );
    shade(canvas, card, [8, 10, 16], CARD_ALPHA * shown);
    draw_text(canvas, &laid, x, y, shown);
    Ok(())
}
