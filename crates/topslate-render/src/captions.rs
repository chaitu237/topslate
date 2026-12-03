//! Captions: words grouped into short phrases, the spoken word highlighted,
//! a dark band added when the picture behind would make the text hard to read.

use tiny_skia::Pixmap;
use topslate_core::{Flicks, WordCue};
use topslate_data::{CaptionStyle, SafeZone};

use crate::RenderError;
use crate::paint::{at, draw_text, shade};
use crate::text::{Fonts, Span, drawable};

/// A pause longer than this between two words starts a new phrase.
const PAUSE: Flicks = Flicks::from_millis(600);
/// How dark the band behind hard-to-read text is.
const SCRIM_ALPHA: f32 = 0.62;

/// Words shown together, from `start` until the next phrase begins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptionLine {
    pub words: Vec<WordCue>,
    pub start: Flicks,
    pub end: Flicks,
}

impl CaptionLine {
    pub fn text(&self) -> String {
        self.words
            .iter()
            .map(|w| w.word.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// Groups words into phrases of at most `max_chars` characters. A phrase also
/// ends after a word that ends a sentence and before a pause. A single word
/// longer than the limit gets a phrase to itself. Words that are blank are
/// left out. Each phrase lasts until the next one starts.
pub fn caption_lines(cues: &[WordCue], max_chars: usize) -> Vec<CaptionLine> {
    let mut lines: Vec<CaptionLine> = Vec::new();
    let mut current: Vec<WordCue> = Vec::new();
    let mut length = 0;
    for cue in cues {
        let word = cue.word.trim();
        if word.is_empty() {
            continue;
        }
        let chars = word.chars().count();
        let breaks = current.last().is_some_and(|last| {
            length + 1 + chars > max_chars
                || last.word.trim_end().ends_with(['.', '!', '?', '।'])
                || cue.start - last.end > PAUSE
        });
        if breaks {
            push_line(&mut lines, std::mem::take(&mut current));
            length = 0;
        }
        length += if current.is_empty() { chars } else { chars + 1 };
        current.push(WordCue {
            word: word.to_string(),
            start: cue.start,
            end: cue.end,
        });
    }
    push_line(&mut lines, current);
    for i in 1..lines.len() {
        let next_start = lines[i].start;
        lines[i - 1].end = next_start;
    }
    lines
}

fn push_line(lines: &mut Vec<CaptionLine>, words: Vec<WordCue>) {
    if let (Some(first), Some(last)) = (words.first(), words.last()) {
        let (start, end) = (first.start, last.end);
        lines.push(CaptionLine { words, start, end });
    }
}

/// The WCAG contrast ratio between two colours, from 1 (none) to 21.
pub fn contrast_ratio(a: [u8; 3], b: [u8; 3]) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    let (light, dark) = if la > lb { (la, lb) } else { (lb, la) };
    (light + 0.05) / (dark + 0.05)
}

fn luminance(rgb: [u8; 3]) -> f32 {
    let channel = |v: u8| {
        let c = f32::from(v) / 255.0;
        if c <= 0.039_28 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(rgb[0]) + 0.7152 * channel(rgb[1]) + 0.0722 * channel(rgb[2])
}

/// Draws the phrase being spoken at `offset` into the scene.
pub(crate) fn draw_caption(
    canvas: &mut Pixmap,
    fonts: &Fonts,
    style: &CaptionStyle,
    zone: &SafeZone,
    cues: &[WordCue],
    offset: Flicks,
) -> Result<(), RenderError> {
    let cleaned: Vec<WordCue> = cues
        .iter()
        .map(|cue| WordCue {
            word: drawable(&cue.word, fonts).trim().to_string(),
            start: cue.start,
            end: cue.end,
        })
        .filter(|cue| !cue.word.is_empty())
        .collect();
    let Some(line) = caption_lines(&cleaned, style.max_chars)
        .into_iter()
        .find(|line| line.start <= offset && offset < line.end)
    else {
        return Ok(());
    };

    let (w, h) = (canvas.width() as f32, canvas.height() as f32);
    let mut size = style.size * w.min(h);
    let padding = (size * 0.3).round();
    let width = w * (1.0 - 2.0 * zone.side) - 2.0 * padding;

    let mut spans = Vec::new();
    for (i, word) in line.words.iter().enumerate() {
        if i > 0 {
            spans.push(Span {
                text: " ",
                rgb: style.text,
            });
        }
        let spoken = word.start <= offset && offset < word.end;
        spans.push(Span {
            text: &word.word,
            rgb: if spoken { style.highlight } else { style.text },
        });
    }

    // Shrink the text until it fits in the allowed number of lines.
    let mut laid = fonts.lay_out(&spans, &style.family, style.weight, size, Some(width))?;
    for _ in 0..6 {
        if laid.lines <= style.max_lines {
            break;
        }
        size *= 0.9;
        laid = fonts.lay_out(&spans, &style.family, style.weight, size, Some(width))?;
    }
    if laid.ink.is_empty() {
        return Ok(());
    }

    let origin_x = (w * zone.side + padding).round() as i32;
    let bottom = h * (1.0 - zone.bottom) - padding;
    let origin_y = (bottom - laid.height).round() as i32;
    let band = (
        (origin_x + laid.left) as f32 - padding,
        origin_y as f32 - padding,
        (origin_x + laid.right) as f32 + padding,
        bottom + padding,
    );
    if hard_to_read(canvas, band, style.text, style.min_contrast) {
        shade(canvas, band, [0, 0, 0], SCRIM_ALPHA);
    }
    draw_text(canvas, &laid, origin_x, origin_y, 1.0);
    Ok(())
}

/// Whether more than one in twenty sampled pixels in `area` contrast too
/// little with the text colour.
fn hard_to_read(canvas: &Pixmap, area: (f32, f32, f32, f32), text: [u8; 3], min: f32) -> bool {
    let (w, h) = (canvas.width() as i32, canvas.height() as i32);
    let x0 = (area.0 as i32).clamp(0, w - 1);
    let x1 = (area.2 as i32).clamp(x0 + 1, w);
    let y0 = (area.1 as i32).clamp(0, h - 1);
    let y1 = (area.3 as i32).clamp(y0 + 1, h);
    let (mut sampled, mut poor) = (0_u32, 0_u32);
    for y in (y0..y1).step_by(3) {
        for x in (x0..x1).step_by(3) {
            sampled += 1;
            if contrast_ratio(text, at(canvas, x as u32, y as u32)) < min {
                poor += 1;
            }
        }
    }
    sampled > 0 && poor * 20 > sampled
}
