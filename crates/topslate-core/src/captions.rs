//! Word timing estimates and reading-rate checks.
//!
//! The word timings here are an estimate from text alone. Real timings come
//! from transcribing the finished voice track; this is the fallback when
//! there is no voice yet.

use unicode_segmentation::UnicodeSegmentation;

use serde::{Deserialize, Serialize};

use crate::time::Flicks;

/// One word and when it is spoken, measured from the start of its scene.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WordCue {
    pub word: String,
    pub start: Flicks,
    pub end: Flicks,
}

/// Spreads the words of `narration` across `duration`, giving longer words
/// more time. Words are never split inside a character cluster, so Indic
/// scripts and emoji stay whole.
pub fn estimate_word_cues(narration: &str, duration: Flicks) -> Vec<WordCue> {
    let trimmed = narration.trim();
    if trimmed.is_empty() || duration <= Flicks::ZERO {
        return Vec::new();
    }

    let mut words: Vec<&str> = trimmed.split_whitespace().collect();
    if words.len() <= 1 && trimmed.chars().count() > 12 {
        // One long run with no spaces: fall back to Unicode word boundaries.
        let by_boundary: Vec<&str> = trimmed.unicode_words().collect();
        if !by_boundary.is_empty() {
            words = by_boundary;
        }
    }

    let weights: Vec<i128> = words
        .iter()
        .map(|w| (w.graphemes(true).count().max(2)) as i128)
        .collect();
    let total_weight: i128 = weights.iter().sum();

    let whole = i128::from(duration.0);
    let lead = whole * 3 / 100;
    let usable = (whole * 94 / 100).max(i128::from(Flicks::from_millis(400).0));

    let mut cursor = lead;
    words
        .iter()
        .zip(weights)
        .map(|(word, weight)| {
            let start = cursor.min(whole);
            cursor += usable * weight / total_weight;
            let end = cursor.min(whole);
            WordCue {
                word: (*word).to_string(),
                start: Flicks(start as i64),
                end: Flicks(end as i64),
            }
        })
        .collect()
}

/// A writing system, for choosing how fast its captions can be read.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Script {
    Latin,
    Devanagari,
    Bengali,
    Gurmukhi,
    Gujarati,
    Odia,
    Tamil,
    Telugu,
    Kannada,
    Malayalam,
}

impl Script {
    pub const ALL: [Script; 10] = [
        Script::Latin,
        Script::Devanagari,
        Script::Bengali,
        Script::Gurmukhi,
        Script::Gujarati,
        Script::Odia,
        Script::Tamil,
        Script::Telugu,
        Script::Kannada,
        Script::Malayalam,
    ];

    /// The name used in `data/captions.toml`, in lower case.
    pub fn name(self) -> &'static str {
        match self {
            Script::Latin => "latin",
            Script::Devanagari => "devanagari",
            Script::Bengali => "bengali",
            Script::Gurmukhi => "gurmukhi",
            Script::Gujarati => "gujarati",
            Script::Odia => "odia",
            Script::Tamil => "tamil",
            Script::Telugu => "telugu",
            Script::Kannada => "kannada",
            Script::Malayalam => "malayalam",
        }
    }

    /// The name as a person reads it.
    pub fn title(self) -> &'static str {
        match self {
            Script::Latin => "Latin",
            Script::Devanagari => "Devanagari",
            Script::Bengali => "Bengali",
            Script::Gurmukhi => "Gurmukhi",
            Script::Gujarati => "Gujarati",
            Script::Odia => "Odia",
            Script::Tamil => "Tamil",
            Script::Telugu => "Telugu",
            Script::Kannada => "Kannada",
            Script::Malayalam => "Malayalam",
        }
    }

    pub fn from_name(name: &str) -> Option<Script> {
        Script::ALL.into_iter().find(|s| s.name() == name)
    }

    /// The script of one letter, by its Unicode block; `None` for digits, marks of punctuation and
    /// letters of scripts not listed.
    fn of(c: char) -> Option<Script> {
        let script = match u32::from(c) {
            0x0900..=0x097F => Script::Devanagari,
            0x0980..=0x09FF => Script::Bengali,
            0x0A00..=0x0A7F => Script::Gurmukhi,
            0x0A80..=0x0AFF => Script::Gujarati,
            0x0B00..=0x0B7F => Script::Odia,
            0x0B80..=0x0BFF => Script::Tamil,
            0x0C00..=0x0C7F => Script::Telugu,
            0x0C80..=0x0CFF => Script::Kannada,
            0x0D00..=0x0D7F => Script::Malayalam,
            _ if c.is_ascii_alphabetic() => Script::Latin,
            0x00C0..=0x024F => Script::Latin,
            _ => return None,
        };
        // Indian digits are digits, not letters.
        (!c.is_numeric()).then_some(script)
    }
}

/// How fast captions can be read, per script, and the two fixed parts of a reading time.
#[derive(Clone, Debug, PartialEq)]
pub struct ReadingRates {
    /// Visible characters a second for Latin letters, and for any script with no rate of its own.
    pub latin: f64,
    /// Visible characters a second for other scripts.
    pub others: Vec<(Script, f64)>,
    /// Added for an on-screen callout.
    pub callout_ms: i64,
    /// No scene needs less than this.
    pub floor_ms: i64,
}

impl Default for ReadingRates {
    /// The rate used before rates were data (A3): 23.5 characters a second for every script.
    fn default() -> ReadingRates {
        ReadingRates {
            latin: 23.5,
            others: Vec::new(),
            callout_ms: 450,
            floor_ms: 1_800,
        }
    }
}

/// The script most of a text's letters are written in; Latin when it has no letters. A tie goes
/// to the script listed first in `Script::ALL`.
pub fn script_of(text: &str) -> Script {
    let mut counts = [0usize; Script::ALL.len()];
    for script in text.chars().filter_map(Script::of) {
        if let Some(i) = Script::ALL.iter().position(|s| *s == script) {
            counts[i] += 1;
        }
    }
    let mut best = 0;
    for (i, count) in counts.iter().enumerate() {
        if *count > counts[best] {
            best = i;
        }
    }
    Script::ALL[best]
}

/// How long a text needs, the script that decided it, and whether that script had no rate of its
/// own (so the Latin rate was used).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ReadTime {
    pub needed: Flicks,
    pub script: Script,
    pub fell_back: bool,
}

/// The shortest time a viewer needs for a narration and its callout, at the rate for its script.
pub fn read_time(narration: &str, callout: Option<&str>, rates: &ReadingRates) -> ReadTime {
    let script = script_of(narration);
    let own = rates
        .others
        .iter()
        .find(|(s, _)| *s == script)
        .map(|(_, rate)| *rate);
    let (rate, fell_back) = match (script, own) {
        (Script::Latin, _) => (rates.latin, false),
        (_, Some(rate)) => (rate, false),
        (_, None) => (rates.latin, true),
    };
    let chars = narration.trim().graphemes(true).count() as f64;
    // Whole milliseconds, rounded down, as the fixed rate did before.
    let narration_ms = if rate > 0.0 {
        (chars * 1_000.0 / rate) as i64
    } else {
        0
    };
    let callout_ms = match callout {
        Some(text) if !text.trim().is_empty() => rates.callout_ms,
        _ => 0,
    };
    ReadTime {
        needed: Flicks::from_millis((narration_ms + callout_ms).max(rates.floor_ms)),
        script,
        fell_back,
    }
}

/// The shortest time a viewer needs to take in a scene's narration, and its
/// on-screen callout if it has one: 23.5 characters per second, 0.45 seconds
/// for a callout, never less than 1.8 seconds.
///
/// A character here is what a reader sees as one (a grapheme cluster). Counting
/// code points would charge Devanagari and other Indic scripts for every vowel
/// sign and joined consonant, and wrongly warn that a scene is too fast.
pub fn min_read_time(narration: &str, callout: Option<&str>) -> Flicks {
    let chars = narration.trim().graphemes(true).count() as i64;
    let narration_ms = chars * 2_000 / 47;
    let callout_ms = match callout {
        Some(text) if !text.trim().is_empty() => 450,
        _ => 0,
    };
    Flicks::from_millis((narration_ms + callout_ms).max(1_800))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_cues_keep_devanagari_and_emoji_whole() {
        let cues = estimate_word_cues("बैटरी क्षमता 🚀 450 Wh/kg", Flicks::from_millis(4_000));
        assert_eq!(cues.len(), 5);
        assert_eq!(cues[0].word, "बैटरी");
        assert_eq!(cues[0].start, Flicks::from_millis(120));
        assert!(cues.windows(2).all(|w| w[0].end <= w[1].start));
        assert!(cues.last().unwrap().end <= Flicks::from_millis(4_000));
    }

    #[test]
    fn word_cues_handle_degenerate_input() {
        assert!(estimate_word_cues("", Flicks::from_millis(4_000)).is_empty());
        assert!(estimate_word_cues("   ", Flicks::from_millis(4_000)).is_empty());
        assert!(estimate_word_cues("word", Flicks::ZERO).is_empty());
        assert_eq!(
            estimate_word_cues("🚀", Flicks::from_millis(2_000)).len(),
            1
        );
    }

    #[test]
    fn unspaced_text_is_broken_at_word_boundaries() {
        let cues = estimate_word_cues("solid-state,batteries;charge", Flicks::from_millis(3_000));
        assert!(cues.len() >= 3, "got {cues:?}");
    }

    #[test]
    fn read_time_has_a_floor_and_counts_callouts() {
        assert_eq!(
            min_read_time("Short line", None),
            Flicks::from_millis(1_800)
        );
        let text = "a".repeat(94);
        assert_eq!(min_read_time(&text, None), Flicks::from_millis(4_000));
        assert_eq!(
            min_read_time(&text, Some("450 Wh/kg")),
            Flicks::from_millis(4_450)
        );
        assert_eq!(min_read_time(&text, Some("  ")), Flicks::from_millis(4_000));
    }

    #[test]
    fn reading_time_counts_what_a_reader_sees_not_code_points() {
        // Devanagari writes vowel signs and joined consonants as extra code points on one
        // visible character. A Hindi line and a Latin line with the same number of
        // visible characters take the same time to read.
        let hindi =
            "सॉलिड-स्टेट बैटरी में तरल की जगह ठोस पदार्थ की एक पतली परत होती है और यह ज़्यादा सुरक्षित है";
        let seen = hindi.trim().graphemes(true).count();
        assert!(
            hindi.chars().count() > seen + 20,
            "the sample must have many combining marks"
        );
        let latin = "x".repeat(seen);
        assert_eq!(min_read_time(hindi, None), min_read_time(&latin, None));
        assert!(min_read_time(hindi, None) > Flicks::from_millis(1_800));
    }

    const HINDI_60: &str = "आज हर लिथियम आयन बैटरी अपने आयनों को एक ज्वलनशील तरल से गुज़ारती है";

    fn rates(others: &[(Script, f64)]) -> ReadingRates {
        ReadingRates {
            others: others.to_vec(),
            ..ReadingRates::default()
        }
    }

    #[test]
    fn a_hindi_line_is_timed_at_the_devanagari_rate_when_there_is_one() {
        let seen = HINDI_60.graphemes(true).count() as i64;
        // At 23.5 a second the line needs seen/23.5 s; at 15 a second, seen/15 s.
        let latin = read_time(HINDI_60, None, &ReadingRates::default());
        assert_eq!(latin.needed, Flicks::from_millis(seen * 2_000 / 47));
        assert_eq!(latin.script, Script::Devanagari);
        assert!(latin.fell_back, "no Devanagari rate was given");
        let devanagari = read_time(HINDI_60, None, &rates(&[(Script::Devanagari, 15.0)]));
        assert_eq!(devanagari.needed, Flicks::from_millis(seen * 1_000 / 15));
        assert!(!devanagari.fell_back);
        // The callout and the floor are the data's.
        let custom = ReadingRates {
            callout_ms: 1_000,
            floor_ms: 9_000,
            ..ReadingRates::default()
        };
        assert_eq!(
            read_time("short", Some("4.5 MPa"), &custom).needed,
            Flicks::from_millis(9_000)
        );
        // The callout's time is the data's too: 47 characters is 2 s at 23.5 a second.
        let callout = ReadingRates {
            callout_ms: 1_000,
            floor_ms: 0,
            ..ReadingRates::default()
        };
        let text = "a".repeat(47);
        assert_eq!(
            read_time(&text, Some("4.5 MPa"), &callout).needed,
            Flicks::from_millis(3_000)
        );
    }

    #[test]
    fn the_script_is_the_one_most_letters_are_in_and_digits_and_marks_do_not_count() {
        assert_eq!(
            script_of("इस नई solid-state technology से फ़ोन दस मिनट में चार्ज होता"),
            Script::Devanagari
        );
        assert_eq!(script_of("Battery 450 Wh/kg का"), Script::Latin);
        assert_eq!(script_of("450 - 2026 !!"), Script::Latin);
        // Devanagari digits are digits: two Latin letters outweigh eight of them.
        assert_eq!(script_of("१२३४५६७८ ok"), Script::Latin);
        assert_eq!(script_of(""), Script::Latin);
        assert_eq!(script_of("லித்தியம் பேட்டரி"), Script::Tamil);
        assert_eq!(script_of("ਬੈਟਰੀ ਦੀ ਸਮਰੱਥਾ"), Script::Gurmukhi);
        assert_eq!(script_of("ব্যাটারি"), Script::Bengali);
    }

    #[test]
    fn script_names_go_both_ways() {
        for script in Script::ALL {
            assert_eq!(Script::from_name(script.name()), Some(script));
            assert!(!script.title().is_empty());
        }
        assert_eq!(Script::from_name("devanagari"), Some(Script::Devanagari));
        assert_eq!(Script::Devanagari.title(), "Devanagari");
        assert_eq!(Script::from_name("klingon"), None);
    }

    #[test]
    fn the_default_rates_give_the_same_times_as_before() {
        for text in ["Short line", &"a".repeat(94), HINDI_60] {
            for callout in [None, Some("450 Wh/kg")] {
                assert_eq!(
                    read_time(text, callout, &ReadingRates::default()).needed,
                    min_read_time(text, callout)
                );
            }
        }
    }
}
