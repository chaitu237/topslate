//! Choosing short moments from a transcript (D7).
//!
//! A model's answer is data. It must be the JSON that was asked for, and the
//! moments it names must lie inside the transcript, last long enough, and not
//! share a word. A moment that does not start and end with a sentence is
//! moved to the nearest sentence, and the move is said. Anything else is
//! refused and nothing is repaired.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::time::Flicks;

/// One word of a transcript, in order. Its number is its place in this list, from 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spoken {
    pub text: String,
    pub start: Flicks,
    pub end: Flicks,
}

/// One moment that can become its own short video.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Moment {
    /// First word, numbered from 1.
    pub first: usize,
    /// Last word, numbered from 1.
    pub last: usize,
    pub title: String,
    pub reason: String,
    pub hook: String,
    /// Set when the words were moved to the nearest sentence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

const FIELDS: [&str; 5] = ["first", "last", "title", "reason", "hook"];

/// Checks a model's answer against the transcript.
///
/// `count` is how many moments were asked for. `min` and `max` are how long
/// each one may be. The error names the moment and the reason.
pub fn check_answer(
    json: &str,
    words: &[Spoken],
    count: usize,
    min: Flicks,
    max: Flicks,
) -> Result<Vec<Moment>, String> {
    let value: Value =
        serde_json::from_str(json).map_err(|_| "the answer is not JSON".to_string())?;
    let asked = read_answer(&value, count)?;
    finish(words, asked, min, max)
}

/// Moments spread evenly through the talk, for the free stand-in. No model is asked.
pub fn evenly_spaced(
    words: &[Spoken],
    count: usize,
    min: Flicks,
    max: Flicks,
) -> Result<Vec<Moment>, String> {
    if words.is_empty() {
        return Err("no words have been heard yet".to_string());
    }
    if count == 0 {
        return Err("ask for at least one highlight".to_string());
    }
    let span = words.last().unwrap().end.0 - words[0].start.0;
    if span <= 0 {
        return Err("the heard words have no length".to_string());
    }
    if (count as i64).saturating_mul(min.0) > span {
        return Err(format!(
            "there is not enough talk for {count} highlights of at least {} s",
            show(min)
        ));
    }
    let fit = span / count as i64;
    let length = fit.clamp(min.0, max.0);
    let spare = span - length * count as i64;
    let stride = length + spare / count as i64;
    let origin = words[0].start.0;
    let mut asked = Vec::with_capacity(count);
    for i in 0..count {
        let from = origin + i as i64 * stride;
        let to = from + length;
        let inside: Vec<usize> = words
            .iter()
            .enumerate()
            .filter(|(_, word)| {
                let middle = word.start.0 + (word.end.0 - word.start.0) / 2;
                middle >= from && middle < to
            })
            .map(|(index, _)| index)
            .collect();
        let (first_index, last_index) = if inside.is_empty() {
            let middle = from + length / 2;
            let index = words
                .iter()
                .enumerate()
                .min_by_key(|(_, word)| {
                    (word.start.0 + (word.end.0 - word.start.0) / 2 - middle).abs()
                })
                .map(|(index, _)| index)
                .unwrap_or(0);
            (index, index)
        } else {
            // A long word whose middle is inside the window can end past it; drop words from the
            // end until the moment fits the length.
            let (first, mut last) = (*inside.first().unwrap(), *inside.last().unwrap());
            while last > first && words[last].end.0 - words[first].start.0 > max.0 {
                last -= 1;
            }
            (first, last)
        };
        let hook = words[first_index..=last_index]
            .iter()
            .take(8)
            .map(|word| word.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        asked.push(Asked {
            first: first_index + 1,
            last: last_index + 1,
            title: format!("Moment {}", i + 1),
            reason: "Picked at an even space through the talk.".to_string(),
            hook,
        });
    }
    finish(words, asked, min, max)
}

struct Asked {
    first: usize,
    last: usize,
    title: String,
    reason: String,
    hook: String,
}

fn read_answer(value: &Value, count: usize) -> Result<Vec<Asked>, String> {
    let Some(object) = value.as_object() else {
        return Err("the answer must be a JSON object".to_string());
    };
    for key in object.keys() {
        if key != "highlights" {
            return Err(format!("the answer has `{key}`, which was not asked for"));
        }
    }
    let Some(items) = object.get("highlights").and_then(Value::as_array) else {
        return Err("the answer has no `highlights` list".to_string());
    };
    if items.len() != count {
        return Err(format!(
            "the answer has {} highlights, and {count} were asked for",
            items.len()
        ));
    }
    let mut asked = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let number = index + 1;
        let Some(object) = item.as_object() else {
            return Err(format!("highlight {number} must be an object"));
        };
        for key in object.keys() {
            if !FIELDS.contains(&key.as_str()) {
                return Err(format!(
                    "highlight {number} has `{key}`, which was not asked for"
                ));
            }
        }
        asked.push(Asked {
            first: number_field(object, "first", number)?,
            last: number_field(object, "last", number)?,
            title: text_field(object, "title", number)?,
            reason: text_field(object, "reason", number)?,
            hook: text_field(object, "hook", number)?,
        });
    }
    Ok(asked)
}

fn number_field(
    object: &serde_json::Map<String, Value>,
    name: &str,
    highlight: usize,
) -> Result<usize, String> {
    match object.get(name).and_then(Value::as_u64) {
        Some(value) if value >= 1 && usize::try_from(value).is_ok() => {
            Ok(usize::try_from(value).unwrap_or(usize::MAX))
        }
        Some(_) => Err(format!(
            "highlight {highlight}: `{name}` must be a word number from 1"
        )),
        None => Err(format!("highlight {highlight} has no `{name}`")),
    }
}

fn text_field(
    object: &serde_json::Map<String, Value>,
    name: &str,
    highlight: usize,
) -> Result<String, String> {
    match object.get(name).and_then(Value::as_str) {
        Some(text) if !text.trim().is_empty() => Ok(text.trim().to_string()),
        Some(_) => Err(format!("highlight {highlight}: `{name}` is empty")),
        None => Err(format!("highlight {highlight} has no `{name}`")),
    }
}

fn finish(
    words: &[Spoken],
    asked: Vec<Asked>,
    min: Flicks,
    max: Flicks,
) -> Result<Vec<Moment>, String> {
    if words.is_empty() {
        return Err("no words have been heard yet".to_string());
    }
    let last_word = words.len();
    for item in &asked {
        if item.first < 1 || item.last > last_word || item.first > item.last {
            return Err(format!(
                "highlight uses words {} to {}, and the transcript is numbered 1 to {last_word}",
                item.first, item.last
            ));
        }
    }
    let (starts, ends, marked) = sentences(words);
    let mut moments = Vec::with_capacity(asked.len());
    for item in asked {
        let length_of =
            |start: usize, end: usize| Flicks(words[end - 1].end.0 - words[start - 1].start.0);
        let allowed = |length: Flicks| length >= min && length <= max;
        let mut start = nearest(&starts, item.first - 1) + 1;
        let mut end = nearest(&ends, item.last - 1) + 1;
        // Moving to the nearest sentence can push a moment past the length allowed when the talk
        // has few sentence marks (the local recogniser writes few for Marathi). If the words as
        // asked are inside the length, they are kept and the note says so.
        let mut no_sentence_fits = false;
        if marked
            && end >= start
            && !allowed(length_of(start, end))
            && item.first <= item.last
            && allowed(length_of(item.first, item.last))
        {
            (start, end, no_sentence_fits) = (item.first, item.last, true);
        }
        if end < start {
            return Err(format!(
                "words {} to {} do not hold a sentence",
                item.first, item.last
            ));
        }
        let note = if no_sentence_fits {
            Some(
                "no sentence starts and ends inside the length, so the moment keeps the words asked for"
                    .to_string(),
            )
        } else if start != item.first || end != item.last {
            let mut parts = Vec::new();
            if start != item.first {
                parts.push(format!(
                    "the start moved from word {} to word {start}",
                    item.first
                ));
            }
            if end != item.last {
                parts.push(format!(
                    "the end moved from word {} to word {end}",
                    item.last
                ));
            }
            let mut note = parts.join(", and ");
            if marked {
                note.push_str(", so the moment starts and ends with a sentence");
            }
            Some(note)
        } else {
            None
        };
        let length = Flicks(words[end - 1].end.0 - words[start - 1].start.0);
        if length < min || length > max {
            return Err(format!(
                "highlight from word {start} to word {end} is {} s, and a highlight must be between {} and {} seconds",
                show(length),
                show(min),
                show(max)
            ));
        }
        moments.push(Moment {
            first: start,
            last: end,
            title: item.title,
            reason: item.reason,
            hook: item.hook,
            note,
        });
    }
    let mut order: Vec<usize> = (0..moments.len()).collect();
    order.sort_by_key(|index| moments[*index].first);
    for pair in order.windows(2) {
        let (earlier, later) = (&moments[pair[0]], &moments[pair[1]]);
        if later.first <= earlier.last {
            return Err(format!(
                "two highlights both use word {}",
                later.first.max(earlier.first)
            ));
        }
    }
    Ok(moments)
}

/// Sentence starts and ends, as indexes into `words`. When nothing is marked
/// as a sentence, every word is its own boundary.
fn sentences(words: &[Spoken]) -> (Vec<usize>, Vec<usize>, bool) {
    let marked = words.iter().any(|word| ends_sentence(&word.text));
    if !marked {
        let all: Vec<usize> = (0..words.len()).collect();
        return (all.clone(), all, false);
    }
    let mut starts = vec![0];
    let mut ends = Vec::new();
    for (index, word) in words.iter().enumerate() {
        if ends_sentence(&word.text) {
            ends.push(index);
            if index + 1 < words.len() {
                starts.push(index + 1);
            }
        }
    }
    if ends.is_empty() {
        ends.push(words.len() - 1);
    }
    (starts, ends, true)
}

fn ends_sentence(text: &str) -> bool {
    text.trim()
        .trim_end_matches(['"', '\'', '”', '’', ')', '»'])
        .ends_with(['.', '!', '?', '।', '॥'])
}

fn nearest(candidates: &[usize], at: usize) -> usize {
    candidates
        .iter()
        .min_by_key(|index| (index.abs_diff(at), **index))
        .copied()
        .unwrap_or(at)
}

fn show(time: Flicks) -> String {
    let tenths = (time.to_millis().abs() + 50) / 100;
    format!("{}.{}", tenths / 10, tenths % 10)
}
