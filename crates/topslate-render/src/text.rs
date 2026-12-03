//! Fonts and text layout, using only the fonts bundled with the program, so
//! the same caption gives the same pixels on every machine.

use std::sync::{Arc, Mutex, MutexGuard};

use cosmic_text::{
    Align, Attrs, Buffer, Color, Fallback, Family, FontSystem, Metrics, Shaping, SwashCache,
    Weight, Wrap,
};
use unicode_script::Script;

use crate::RenderError;

/// The bundled fonts, packed by `build.rs` (deflate, with a zlib header), in fallback order.
macro_rules! packed {
    ($name:literal) => {
        (
            $name,
            include_bytes!(concat!(env!("OUT_DIR"), "/", $name, ".ttf.z")) as &[u8],
        )
    };
}

const PACKED: [(&str, &[u8]); 10] = [
    packed!("Inter"),
    packed!("NotoSansDevanagari"),
    packed!("NotoSansBengali"),
    packed!("NotoSansTamil"),
    packed!("NotoSansTelugu"),
    packed!("NotoSansGujarati"),
    packed!("NotoSansKannada"),
    packed!("NotoSansMalayalam"),
    packed!("NotoSansGurmukhi"),
    packed!("NotoSansOriya"),
];

/// The bundled fonts, unpacked: each one's name (its folder in `assets/fonts`) and its file's bytes.
pub fn unpacked_fonts() -> Vec<(&'static str, Vec<u8>)> {
    PACKED
        .iter()
        .map(|(name, packed)| {
            // Packed by this program's own build from the files in the repository; a test checks
            // each one unpacks to its file, so a failure here is a broken build, not bad input.
            let bytes = miniz_oxide::inflate::decompress_to_vec_zlib(packed)
                .unwrap_or_else(|e| panic!("the bundled font {name} does not unpack: {e:?}"));
            (*name, bytes)
        })
        .collect()
}

/// How many bytes the packed fonts take inside the program.
pub fn packed_font_bytes() -> usize {
    PACKED.iter().map(|(_, packed)| packed.len()).sum()
}

/// Fallback order for characters the chosen font lacks: only bundled fonts.
struct Bundled;

impl Fallback for Bundled {
    fn common_fallback(&self) -> &[&'static str] {
        &[
            "Inter",
            "Noto Sans Devanagari",
            "Noto Sans Bengali",
            "Noto Sans Tamil",
            "Noto Sans Telugu",
            "Noto Sans Gujarati",
            "Noto Sans Kannada",
            "Noto Sans Malayalam",
            "Noto Sans Gurmukhi",
            "Noto Sans Oriya",
        ]
    }
    fn forbidden_fallback(&self) -> &[&'static str] {
        &[]
    }
    fn script_fallback(&self, script: Script, _locale: &str) -> &[&'static str] {
        match script {
            Script::Devanagari => &["Noto Sans Devanagari"],
            Script::Bengali => &["Noto Sans Bengali"],
            Script::Tamil => &["Noto Sans Tamil"],
            Script::Telugu => &["Noto Sans Telugu"],
            Script::Gujarati => &["Noto Sans Gujarati"],
            Script::Kannada => &["Noto Sans Kannada"],
            Script::Malayalam => &["Noto Sans Malayalam"],
            Script::Gurmukhi => &["Noto Sans Gurmukhi"],
            Script::Oriya => &["Noto Sans Oriya"],
            _ => &[],
        }
    }
}

/// The bundled fonts, ready to lay out text. Shared between threads.
pub struct Fonts {
    inner: Mutex<Inner>,
}

struct Inner {
    system: FontSystem,
    glyphs: SwashCache,
}

/// One pixel of text: where, what colour, how much coverage.
#[derive(Copy, Clone, Debug)]
pub(crate) struct Ink {
    pub x: i32,
    pub y: i32,
    pub rgb: [u8; 3],
    pub alpha: u8,
}

/// Laid-out text, positioned from its own top-left corner.
pub(crate) struct Laid {
    pub ink: Vec<Ink>,
    /// The horizontal extent of the ink: first and one-past-last column.
    pub left: i32,
    pub right: i32,
    /// Height of the line boxes.
    pub height: f32,
    pub lines: usize,
}

/// A run of text in one colour.
pub(crate) struct Span<'a> {
    pub text: &'a str,
    pub rgb: [u8; 3],
}

impl Fonts {
    pub fn bundled() -> Fonts {
        let mut db = fontdb::Database::new();
        for (_, data) in unpacked_fonts() {
            db.load_font_source(fontdb::Source::Binary(Arc::new(data)));
        }
        Fonts {
            inner: Mutex::new(Inner {
                system: FontSystem::new_with_locale_and_db_and_fallback(
                    "en-US".to_string(),
                    db,
                    Bundled,
                ),
                glyphs: SwashCache::new(),
            }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }

    pub(crate) fn has_family(&self, family: &str) -> bool {
        let mut inner = self.lock();
        inner
            .system
            .db_mut()
            .faces()
            .any(|face| face.families.iter().any(|(name, _)| name == family))
    }

    /// Whether some bundled font can draw `c`. Spaces, joiners and variation
    /// selectors draw nothing and count as covered.
    pub(crate) fn covers(&self, c: char) -> bool {
        if c.is_whitespace()
            || c.is_control()
            || matches!(c, '\u{200C}' | '\u{200D}' | '\u{FE00}'..='\u{FE0F}')
        {
            return true;
        }
        let mut inner = self.lock();
        let ids: Vec<_> = inner.system.db_mut().faces().map(|f| f.id).collect();
        ids.into_iter().any(|id| {
            inner
                .system
                .get_font(id, Weight::NORMAL)
                .is_some_and(|font| font.as_swash().charmap().map(c) != 0)
        })
    }

    /// Lays out `spans` at `size` pixels, centred and wrapped within `width`.
    pub(crate) fn lay_out(
        &self,
        spans: &[Span<'_>],
        family: &str,
        weight: u16,
        size: f32,
        width: Option<f32>,
    ) -> Result<Laid, RenderError> {
        let mut inner = self.lock();
        let Inner { system, glyphs } = &mut *inner;
        let metrics = Metrics::new(size, (size * 1.25).round());
        let mut buffer = Buffer::new(system, metrics);
        buffer.set_wrap(Wrap::WordOrGlyph);
        buffer.set_size(width, None);
        let base = Attrs::new()
            .family(Family::Name(family))
            .weight(Weight(weight));
        let rich = spans.iter().map(|span| {
            let [r, g, b] = span.rgb;
            (span.text, base.clone().color(Color::rgb(r, g, b)))
        });
        buffer.set_rich_text(rich, &base, Shaping::Advanced, width.map(|_| Align::Center));

        let mut ink = Vec::new();
        buffer.draw(
            system,
            glyphs,
            Color::rgb(255, 255, 255),
            |x, y, w, h, colour| {
                if colour.a() == 0 {
                    return;
                }
                for dy in 0..h as i32 {
                    for dx in 0..w as i32 {
                        ink.push(Ink {
                            x: x + dx,
                            y: y + dy,
                            rgb: [colour.r(), colour.g(), colour.b()],
                            alpha: colour.a(),
                        });
                    }
                }
            },
        );
        let lines = buffer.layout_runs().count();
        let left = ink.iter().map(|i| i.x).min().unwrap_or(0);
        let right = ink.iter().map(|i| i.x + 1).max().unwrap_or(0);
        Ok(Laid {
            ink,
            left,
            right,
            height: lines as f32 * metrics.line_height,
            lines,
        })
    }
}

/// Every character in `text` that no bundled font can draw, each once, in
/// the order they first appear. Such characters are left out of captions.
pub fn uncovered_characters(text: &str, fonts: &Fonts) -> Vec<char> {
    let mut missing = Vec::new();
    for c in text.chars() {
        if !missing.contains(&c) && !fonts.covers(c) {
            missing.push(c);
        }
    }
    missing
}

/// `text` without the characters no bundled font can draw.
pub(crate) fn drawable(text: &str, fonts: &Fonts) -> String {
    text.chars().filter(|c| fonts.covers(*c)).collect()
}
