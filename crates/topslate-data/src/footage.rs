//! `data/fillers.toml` and `data/footage.toml`: cutting footage by its words, and hearing them.

use serde::Deserialize;
use topslate_core::Flicks;
use topslate_core::transcript::CutRules;

use crate::DataError;

fn invalid(file: &'static str, reason: impl Into<String>) -> DataError {
    DataError::Invalid {
        file,
        reason: reason.into(),
    }
}

/// The filler words of one language.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FillerList {
    /// The language's code, such as `en` or `hi`.
    pub code: String,
    /// Who read the list. Empty: not yet checked by a speaker of the language.
    pub checked_by: String,
    /// Removed wherever they are heard.
    pub always: Vec<String>,
    /// Removed only when standing alone.
    pub alone: Vec<String>,
}

/// How `topslate cut` cuts, and what it takes for a filler.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fillers {
    pub handle: Flicks,
    pub alone_gap: Flicks,
    pub languages: Vec<FillerList>,
}

impl Fillers {
    /// The rules for a cut, with the lists of every language together: a talk
    /// often mixes them, and a word of one language is rarely a word of another.
    pub fn rules(&self) -> CutRules {
        let all = |pick: fn(&FillerList) -> &Vec<String>| {
            self.languages
                .iter()
                .flat_map(|l| pick(l).iter().cloned())
                .collect()
        };
        CutRules {
            handle: self.handle,
            alone_gap: self.alone_gap,
            always: all(|l| &l.always),
            alone: all(|l| &l.alone),
        }
    }

    /// The languages whose list no speaker has checked yet.
    pub fn unchecked(&self) -> Vec<&str> {
        self.languages
            .iter()
            .filter(|l| l.checked_by.trim().is_empty())
            .map(|l| l.code.as_str())
            .collect()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FillersFile {
    handle_ms: i64,
    alone_gap_ms: i64,
    language: Vec<FillerList>,
}

pub fn parse_fillers(text: &str) -> Result<Fillers, DataError> {
    const FILE: &str = "data/fillers.toml";
    let file: FillersFile = toml::from_str(text).map_err(|e| invalid(FILE, e.to_string()))?;
    if !(0..=1_000).contains(&file.handle_ms) {
        return Err(invalid(FILE, "handle_ms must be 0 to 1000"));
    }
    if !(0..=5_000).contains(&file.alone_gap_ms) {
        return Err(invalid(FILE, "alone_gap_ms must be 0 to 5000"));
    }
    if file.language.is_empty() {
        return Err(invalid(FILE, "at least one `[[language]]` is needed"));
    }
    for (index, list) in file.language.iter().enumerate() {
        if list.code.trim().is_empty() {
            return Err(invalid(FILE, "a language has no code"));
        }
        if file.language[..index].iter().any(|l| l.code == list.code) {
            return Err(invalid(FILE, format!("`{}` is listed twice", list.code)));
        }
        for word in list.always.iter().chain(&list.alone) {
            if word.trim().is_empty() || word.split_whitespace().count() != 1 {
                return Err(invalid(
                    FILE,
                    format!("{}: a filler is one word, and `{word}` is not", list.code),
                ));
            }
        }
        if let Some(both) = list.always.iter().find(|w| list.alone.contains(w)) {
            return Err(invalid(
                FILE,
                format!("{}: `{both}` is in both lists", list.code),
            ));
        }
    }
    Ok(Fillers {
        handle: Flicks::from_millis(file.handle_ms),
        alone_gap: Flicks::from_millis(file.alone_gap_ms),
        languages: file.language,
    })
}

/// How the words of a video are heard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FootageSettings {
    /// The sidecar that hears them unless another is named.
    pub recogniser: String,
    /// About how long one piece of a long video is.
    pub piece: Flicks,
    /// How far either side of that length a quiet moment is looked for.
    pub search: Flicks,
    /// How the 9:16 window follows its subject.
    pub reframe: ReframeSettings,
}

/// How a wide video is shown in a 9:16 frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReframeSettings {
    pub rules: topslate_core::reframe::ReframeRules,
    pub samples_per_second: u32,
    pub sample_width: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FootageFile {
    transcribe: TranscribeSection,
    reframe: ReframeSection,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReframeSection {
    samples_per_second: u32,
    sample_width: u32,
    speed_per_second: u32,
    dead_zone: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TranscribeSection {
    recogniser: String,
    piece_seconds: i64,
    search_seconds: i64,
}

pub fn parse_footage(text: &str) -> Result<FootageSettings, DataError> {
    const FILE: &str = "data/footage.toml";
    let file: FootageFile = toml::from_str(text).map_err(|e| invalid(FILE, e.to_string()))?;
    let t = file.transcribe;
    if t.recogniser.trim().is_empty() {
        return Err(invalid(FILE, "recogniser must name a sidecar"));
    }
    if !(20..=1_200).contains(&t.piece_seconds) {
        return Err(invalid(FILE, "piece_seconds must be 20 to 1200"));
    }
    if t.search_seconds < 0 || t.search_seconds * 2 >= t.piece_seconds {
        return Err(invalid(
            FILE,
            "search_seconds must be less than half of piece_seconds",
        ));
    }
    let r = file.reframe;
    if !(1..=30).contains(&r.samples_per_second) {
        return Err(invalid(FILE, "samples_per_second must be 1 to 30"));
    }
    if !(16..=640).contains(&r.sample_width) {
        return Err(invalid(FILE, "sample_width must be 16 to 640"));
    }
    if !(1..=5_000).contains(&r.speed_per_second) || r.dead_zone > 500 {
        return Err(invalid(
            FILE,
            "speed_per_second must be 1 to 5000 and dead_zone at most 500",
        ));
    }
    Ok(FootageSettings {
        recogniser: t.recogniser,
        piece: Flicks::from_millis(t.piece_seconds * 1_000),
        search: Flicks::from_millis(t.search_seconds * 1_000),
        reframe: ReframeSettings {
            rules: topslate_core::reframe::ReframeRules {
                speed_per_second: r.speed_per_second,
                dead_zone: r.dead_zone,
            },
            samples_per_second: r.samples_per_second,
            sample_width: r.sample_width,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILLERS: &str = include_str!("../../../data/fillers.toml");
    const FOOTAGE: &str = include_str!("../../../data/footage.toml");

    #[test]
    fn the_filler_lists_load_and_say_which_are_not_yet_checked() {
        let fillers = parse_fillers(FILLERS).unwrap();
        assert_eq!(fillers.handle, Flicks::from_millis(80));
        let rules = fillers.rules();
        assert!(rules.always.contains(&"um".to_string()));
        assert!(rules.alone.contains(&"तो".to_string()));
        assert!(rules.alone.contains(&"मतलब".to_string()));
        assert!(!rules.always.contains(&"तो".to_string()));
        // The owner kept the Hindi list on 2026-11-16, so none are waiting.
        assert!(fillers.unchecked().is_empty(), "{:?}", fillers.unchecked());
        let hindi = fillers.languages.iter().find(|l| l.code == "hi").unwrap();
        assert_eq!(hindi.checked_by, "the owner, 2026-11-16");
        assert!(
            fillers.languages.iter().all(|l| l.code != "mr"),
            "no Marathi list is invented"
        );
    }

    #[test]
    fn a_filler_file_with_a_mistake_is_refused() {
        for (from, to) in [
            ("handle_ms = 80", "handle_ms = -1"),
            ("\"um\", \"uh\"", "\"you know\", \"uh\""),
            ("alone = [\"so\"", "alone = [\"um\", \"so\""),
            ("code = \"hi\"", "code = \"en\""),
            (
                "checked_by = \"the owner, 2026-11-16\"",
                "checked = \"the owner, 2026-11-16\"",
            ),
        ] {
            assert!(FILLERS.contains(from), "{from}");
            assert!(parse_fillers(&FILLERS.replace(from, to)).is_err(), "{to}");
        }
    }

    #[test]
    fn the_footage_settings_load_and_are_checked() {
        let settings = parse_footage(FOOTAGE).unwrap();
        assert_eq!(settings.recogniser, "whisper-small");
        assert_eq!(settings.piece, Flicks::from_millis(120_000));
        assert_eq!(settings.search, Flicks::from_millis(15_000));
        assert!(
            parse_footage(&FOOTAGE.replace("search_seconds = 15", "search_seconds = 60")).is_err()
        );
        assert!(
            parse_footage(&FOOTAGE.replace("piece_seconds = 120", "piece_seconds = 5")).is_err()
        );
    }
}
