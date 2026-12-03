//! The free placeholder script (`topslate draft`): the person's own words, one scene a sentence.
//!
//! No model writes anything and nothing is sent anywhere, so it costs nothing and is the same every
//! time. It is not a script a writer would make: it is the idea, read aloud, in scenes, so that a
//! first video can be made at once and the person can change it. A real script comes from
//! `research`, which uses a text model and costs money.

use serde::Serialize;
use topslate_core::{
    Command, Flicks, MAX_SCENE_DURATION, MIN_SCENE_DURATION, Micros, Scene, SceneId,
};
use topslate_data::{CameraTable, DraftSettings};

use crate::{Engine, PipelineError};

/// The most words of a part that make its scene's name.
const TITLE_WORDS: usize = 6;

/// What a draft did.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct DraftReport {
    pub scenes_written: u32,
    /// Always nothing: a draft calls no provider. Said so a reader of the answer need not assume it.
    pub spent: Micros,
}

/// Ends a sentence wherever it stands.
fn ends_always(c: char) -> bool {
    matches!(c, '!' | '?' | '।' | '॥')
}

/// Starts a new part, and is not kept: a colon, a semicolon, a new line.
fn breaks(c: char) -> bool {
    matches!(c, ':' | ';' | '\n')
}

/// Keeps `part` when it has a letter or a digit in it, with its spaces made single and its first
/// letter a capital.
fn keep(parts: &mut Vec<String>, part: &str) {
    let words = part.split_whitespace().collect::<Vec<_>>().join(" ");
    let words = words.trim_end_matches(',').trim();
    if !words.chars().any(char::is_alphanumeric) {
        return;
    }
    let mut chars = words.chars();
    let capital = chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect::<String>())
        .unwrap_or_default();
    parts.push(capital);
}

/// The sentences of `text`. A full stop ends a sentence only before a space or the end, so `3.5`
/// stays whole.
fn sentences(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if breaks(c) {
            keep(&mut out, &current);
            current.clear();
            continue;
        }
        current.push(c);
        let full_stop = c == '.' && chars.peek().is_none_or(|n| n.is_whitespace());
        if ends_always(c) || full_stop {
            // Several marks together ("?!", "...") stay with the sentence they end.
            while let Some(&n) = chars.peek() {
                if ends_always(n) || n == '.' {
                    current.push(n);
                    chars.next();
                } else {
                    break;
                }
            }
            keep(&mut out, &current);
            current.clear();
        }
    }
    keep(&mut out, &current);
    out
}

/// Cuts `words` into as few nearly equal runs as keep each at most `max` long.
fn even_runs(words: &[&str], max: usize) -> Vec<String> {
    let runs = words.len().div_ceil(max).max(1);
    let size = words.len().div_ceil(runs);
    words.chunks(size).map(|run| run.join(" ")).collect()
}

/// A sentence longer than `max` words, cut at its commas, and a piece still too long cut by words.
fn shorten(sentence: &str, max: usize) -> Vec<String> {
    let count = |t: &str| t.split_whitespace().count();
    if count(sentence) <= max {
        return vec![sentence.to_string()];
    }
    let mut out: Vec<String> = Vec::new();
    let mut run = String::new();
    for piece in sentence.split_inclusive(',') {
        if count(piece) > max {
            if !run.trim().is_empty() {
                out.push(std::mem::take(&mut run));
            }
            let words: Vec<&str> = piece.split_whitespace().collect();
            out.extend(even_runs(&words, max));
            continue;
        }
        if count(&run) + count(piece) > max && !run.trim().is_empty() {
            out.push(std::mem::take(&mut run));
        }
        run.push_str(piece);
    }
    if !run.trim().is_empty() {
        out.push(run);
    }
    out
}

/// The parts of an idea, one a scene: its sentences (a colon or a semicolon also starts a part), a
/// long sentence cut at a comma or else by its words, and, when there are more parts than
/// `max_scenes`, the shortest neighbours joined until there are not. No word is dropped or changed
/// except that each part starts with a capital.
pub fn draft_parts(text: &str, settings: &DraftSettings) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    for sentence in sentences(text) {
        for piece in shorten(&sentence, settings.max_words) {
            keep(&mut parts, &piece);
        }
    }
    let words = |t: &String| t.split_whitespace().count();
    while parts.len() > settings.max_scenes.max(1) {
        let at = (0..parts.len() - 1)
            .min_by_key(|&i| words(&parts[i]) + words(&parts[i + 1]))
            .unwrap_or(0);
        let next = parts.remove(at + 1);
        parts[at] = format!("{} {next}", parts[at]);
    }
    parts
}

/// A scene's name: its first words, without the mark that ends them.
fn title_of(part: &str) -> String {
    let words: Vec<&str> = part.split_whitespace().take(TITLE_WORDS).collect();
    words
        .join(" ")
        .trim_end_matches(|c: char| c.is_ascii_punctuation() || ends_always(c))
        .to_string()
}

impl Engine {
    /// Replaces the script with the free placeholder one, made from the brief's own words (the
    /// argument the video makes, or its title when that is empty). Calls nothing and spends nothing.
    pub fn draft(&self) -> Result<DraftReport, PipelineError> {
        let brief = self.brief();
        let text = if brief.thesis.trim().is_empty() {
            brief.title.clone()
        } else {
            brief.thesis.clone()
        };
        let settings = &self.data.home.draft;
        let parts = draft_parts(&text, settings);
        if parts.is_empty() {
            return Err(PipelineError::Data(
                "the idea has no words to make a script from".to_string(),
            ));
        }
        let scenes: Vec<Scene> = parts
            .iter()
            .enumerate()
            .map(|(i, part)| {
                let words = part.split_whitespace().count() as i64;
                let millis = words * 60_000 / i64::from(settings.words_a_minute.max(1));
                let duration = Flicks(
                    Flicks::from_millis(millis)
                        .0
                        .clamp(MIN_SCENE_DURATION.0, MAX_SCENE_DURATION.0),
                );
                Scene {
                    id: SceneId::new(format!("scene_{:02}", i + 1)),
                    title: title_of(part),
                    narration: part.clone(),
                    duration,
                    target_duration: duration,
                    camera_rig: CameraTable::DEFAULT.to_string(),
                    style: "placeholder".to_string(),
                    callout: None,
                    picture: None,
                    voice: None,
                    j_cut_lead: Flicks::ZERO,
                    footage: None,
                }
            })
            .collect();
        let written = scenes.len() as u32;
        let (fps, aspect) = {
            let store = self.lock();
            (store.project().fps, store.project().aspect)
        };
        self.apply(Command::ReplaceScript {
            title: brief.title,
            fps,
            aspect,
            scenes,
        })?;
        Ok(DraftReport {
            scenes_written: written,
            spent: Micros::ZERO,
        })
    }
}
