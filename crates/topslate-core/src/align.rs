//! Matching the words a transcriber heard to the words of the script.
//!
//! Captions should show what the script says; the heard words only say *when*
//! each word is spoken. The two lists are lined up word by word, tolerating
//! small spelling differences, and the script's words are given the heard
//! timings. What does not line up is reported, because it usually means the
//! voice did not say what the script says.
//!
//! Idea from MoneyPrinterTurbo's `subtitle.correct` (MIT), which aligns by edit
//! distance; this is a new implementation, no code copied.

use serde::Serialize;

use crate::captions::WordCue;
use crate::time::Flicks;

/// One way the heard words differ from the script.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Mismatch {
    /// The script has this word; nothing like it was heard.
    Missing { word: String },
    /// The script has `script`; something different was heard in its place.
    Changed {
        script: String,
        heard: String,
        /// The script word contains a digit: numbers are the commonest factual slip.
        number: bool,
    },
    /// This was heard but the script does not have it.
    Extra { heard: String },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Alignment {
    /// The script's words, each with the timing of the word heard in its place.
    pub cues: Vec<WordCue>,
    pub mismatches: Vec<Mismatch>,
    /// 1.0 when every word matched exactly, falling towards 0.0.
    pub similarity: f64,
}

/// A word of the script, or one part of a hyphenated or slashed word.
struct Token {
    /// What it looks like in the script, with its punctuation.
    shown: String,
    /// What is compared: no punctuation, lower case, spelling variants folded.
    key: String,
    /// Tokens with the same group are one word in the script (`solid-state`).
    group: usize,
}

/// Cost of leaving a word out. Under 1.0 so that a word replaced by a quite
/// different one counts as replaced, but over 0.5 so two unrelated words are
/// not matched just because both are short.
const GAP: f64 = 0.8;

/// Gives the script's words the timings of the words heard. `length` is how
/// long the recording is; it bounds the timing of words that were not heard.
/// When nothing was heard there are no cues, and the caller estimates instead.
pub fn align_to_script(script: &str, heard: &[WordCue], length: Flicks) -> Alignment {
    let tokens = script_tokens(script);
    let ears = heard_parts(heard);
    if tokens.is_empty() || ears.is_empty() {
        return Alignment {
            cues: Vec::new(),
            mismatches: Vec::new(),
            similarity: 0.0,
        };
    }

    let (n, m) = (tokens.len(), ears.len());
    let distance = |i: usize, j: usize| word_distance(&tokens[i].key, &ears[j].key);
    // cost[i][j]: the cheapest way to line up the first i script words with the first j heard.
    let mut cost = vec![vec![0.0_f64; m + 1]; n + 1];
    for (i, row) in cost.iter_mut().enumerate().skip(1) {
        row[0] = i as f64 * GAP;
    }
    for (j, first) in cost[0].iter_mut().enumerate().skip(1) {
        *first = j as f64 * GAP;
    }
    for i in 1..=n {
        for j in 1..=m {
            let paired = cost[i - 1][j - 1] + distance(i - 1, j - 1);
            let left_out = cost[i - 1][j] + GAP;
            let extra = cost[i][j - 1] + GAP;
            cost[i][j] = paired.min(left_out).min(extra);
        }
    }

    // Walk back from the end, preferring to pair words when it costs the same.
    let mut paired_with: Vec<Option<usize>> = vec![None; n];
    let mut extras: Vec<usize> = Vec::new();
    let (mut i, mut j) = (n, m);
    while i > 0 || j > 0 {
        if i > 0
            && j > 0
            && (cost[i][j] - (cost[i - 1][j - 1] + distance(i - 1, j - 1))).abs() < 1e-9
        {
            paired_with[i - 1] = Some(j - 1);
            i -= 1;
            j -= 1;
        } else if i > 0 && (cost[i][j] - (cost[i - 1][j] + GAP)).abs() < 1e-9 {
            i -= 1;
        } else {
            extras.push(j - 1);
            j -= 1;
        }
    }
    extras.reverse();

    let mut mismatches = Vec::new();
    // Timing of each script token; None until filled in for words never heard.
    let mut timing: Vec<Option<(Flicks, Flicks)>> = vec![None; n];
    // Words that are the same words written with or without a space between them
    // (`जळण्यासाठीही` heard as `जळण्यासाठी ही`, or `note book` heard as `notebook`).
    let mut joined = vec![false; n];
    for t in 0..n {
        let Some(j) = paired_with[t] else { continue };
        if j + 1 < m
            && extras.contains(&(j + 1))
            && tokens[t].key == format!("{}{}", ears[j].key, ears[j + 1].key)
        {
            timing[t] = Some((ears[j].start, ears[j + 1].end));
            extras.retain(|e| *e != j + 1);
            joined[t] = true;
        } else if t + 1 < n
            && paired_with[t + 1].is_none()
            && ears[j].key == format!("{}{}", tokens[t].key, tokens[t + 1].key)
        {
            let split = Flicks((ears[j].start.0 + ears[j].end.0) / 2);
            timing[t] = Some((ears[j].start, split));
            timing[t + 1] = Some((split, ears[j].end));
            joined[t] = true;
            joined[t + 1] = true;
        } else if t > 0
            && paired_with[t - 1].is_none()
            && !joined[t - 1]
            && ears[j].key == format!("{}{}", tokens[t - 1].key, tokens[t].key)
        {
            let split = Flicks((ears[j].start.0 + ears[j].end.0) / 2);
            timing[t - 1] = Some((ears[j].start, split));
            timing[t] = Some((split, ears[j].end));
            joined[t - 1] = true;
            joined[t] = true;
        }
    }
    for (t, token) in tokens.iter().enumerate() {
        if joined[t] {
            continue;
        }
        match paired_with[t] {
            Some(j) => {
                timing[t] = Some((ears[j].start, ears[j].end));
                if token.key != ears[j].key {
                    mismatches.push(Mismatch::Changed {
                        script: plain(&token.shown),
                        heard: plain(&ears[j].word),
                        number: token.key.chars().any(|c| c.is_numeric()),
                    });
                }
            }
            None => mismatches.push(Mismatch::Missing {
                word: plain(&token.shown),
            }),
        }
    }
    for j in &extras {
        mismatches.push(Mismatch::Extra {
            heard: plain(&ears[*j].word),
        });
    }

    fill_unheard(&tokens, &mut timing, length);

    // Parts of one hyphenated word become one caption word again.
    let mut cues: Vec<WordCue> = Vec::new();
    let mut at = 0;
    while at < n {
        let group = tokens[at].group;
        let mut end_at = at;
        while end_at + 1 < n && tokens[end_at + 1].group == group {
            end_at += 1;
        }
        let first = timing[at].unwrap_or((Flicks::ZERO, Flicks::ZERO));
        let last = timing[end_at].unwrap_or(first);
        let shown = (at..=end_at)
            .map(|t| tokens[t].shown.as_str())
            .collect::<Vec<_>>()
            .join("");
        let floor = cues.last().map_or(Flicks::ZERO, |c: &WordCue| c.end);
        let start = first.0.max(floor);
        cues.push(WordCue {
            word: shown,
            start,
            end: last.1.max(start),
        });
        at = end_at + 1;
    }

    let total: f64 = cost[n][m];
    let similarity = (1.0 - total / n.max(m) as f64).clamp(0.0, 1.0);
    Alignment {
        cues,
        mismatches,
        similarity,
    }
}

/// A word that was heard, or one part of a hyphenated word that was heard.
struct Ear {
    word: String,
    key: String,
    start: Flicks,
    end: Flicks,
}

/// The heard words with hyphenated and slashed words split into parts, each part
/// given its share of the word's time, so both sides are compared part by part.
fn heard_parts(heard: &[WordCue]) -> Vec<Ear> {
    let mut ears = Vec::new();
    for cue in heard {
        let parts: Vec<String> = split_parts(&cue.word)
            .into_iter()
            .filter(|p| !fold(p).is_empty())
            .collect();
        let weights: Vec<i128> = parts
            .iter()
            .map(|p| fold(p).chars().count().max(1) as i128)
            .collect();
        let total: i128 = weights.iter().sum::<i128>().max(1);
        let span = i128::from((cue.end - cue.start).0);
        let mut cursor = i128::from(cue.start.0);
        for (word, weight) in parts.into_iter().zip(weights) {
            let share = span * weight / total;
            ears.push(Ear {
                key: fold(&word),
                word,
                start: Flicks(cursor as i64),
                end: Flicks((cursor + share) as i64),
            });
            cursor += share;
        }
    }
    ears
}

/// Splits a word after each hyphen or slash.
fn split_parts(word: &str) -> Vec<String> {
    let mut part = String::new();
    let mut parts: Vec<String> = Vec::new();
    for c in word.chars() {
        part.push(c);
        if matches!(c, '-' | '\u{2011}' | '/') {
            parts.push(std::mem::take(&mut part));
        }
    }
    if !part.is_empty() {
        parts.push(part);
    }
    parts
}

/// Words never heard get time between their heard neighbours, shared out by length.
fn fill_unheard(tokens: &[Token], timing: &mut [Option<(Flicks, Flicks)>], length: Flicks) {
    let n = tokens.len();
    let mut at = 0;
    while at < n {
        if timing[at].is_some() {
            at += 1;
            continue;
        }
        let run_end = (at..n).find(|&t| timing[t].is_some()).unwrap_or(n);
        let from = if at == 0 {
            Flicks::ZERO
        } else {
            timing[at - 1].map_or(Flicks::ZERO, |t| t.1)
        };
        let to = if run_end == n {
            length.max(from)
        } else {
            timing[run_end].map_or(length, |t| t.0).max(from)
        };
        let weights: Vec<i128> = (at..run_end)
            .map(|t| tokens[t].key.chars().count().max(1) as i128)
            .collect();
        let total: i128 = weights.iter().sum();
        let span = i128::from((to - from).0);
        let mut cursor = i128::from(from.0);
        for (k, t) in (at..run_end).enumerate() {
            let share = span * weights[k] / total.max(1);
            timing[t] = Some((Flicks(cursor as i64), Flicks((cursor + share) as i64)));
            cursor += share;
        }
        at = run_end;
    }
}

/// The script split into words, and hyphenated or slashed words split into parts.
fn script_tokens(script: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    for (group, word) in script.split_whitespace().enumerate() {
        let parts = split_parts(word);
        for shown in parts {
            let key = fold(&shown);
            // A part with nothing to compare (a lone dash) stays out of the alignment.
            if !key.is_empty() {
                tokens.push(Token { shown, key, group });
            }
        }
    }
    tokens
}

/// What decides whether two words are the same word: no punctuation, no case, and
/// the spelling variants of Devanagari that do not change the word folded away.
fn fold(word: &str) -> String {
    word.chars()
        .filter_map(|c| match c {
            // Nukta, zero-width joiners, soft hyphen: not part of which word it is.
            '\u{093C}' | '\u{200C}' | '\u{200D}' | '\u{00AD}' => None,
            // Chandrabindu is written as the anusvara in much modern text.
            '\u{0901}' => Some('\u{0902}'),
            c if is_punctuation(c) => None,
            c => Some(c),
        })
        .flat_map(char::to_lowercase)
        .collect()
}

/// A word as it is named in a message: without the punctuation around it.
fn plain(word: &str) -> String {
    word.trim_matches(is_punctuation).to_string()
}

fn is_punctuation(c: char) -> bool {
    c.is_ascii_punctuation()
        || c.is_whitespace()
        || matches!(c, '\u{0964}' | '\u{0965}' | '\u{2010}'..='\u{2027}' | '\u{2030}'..='\u{205E}' | '\u{3000}'..='\u{303F}')
}

/// Edit distance between two words as a share of the longer one, 0.0 for equal.
fn word_distance(a: &str, b: &str) -> f64 {
    if a == b {
        return 0.0;
    }
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut row = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let substitution = previous[j] + usize::from(ca != cb);
            row.push(substitution.min(previous[j + 1] + 1).min(row[j] + 1));
        }
        previous = row;
    }
    previous[b.len()] as f64 / a.len().max(b.len()).max(1) as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(words: &[&str]) -> Vec<WordCue> {
        words
            .iter()
            .enumerate()
            .map(|(i, w)| WordCue {
                word: (*w).to_string(),
                start: Flicks::from_millis(2_000 + 400 * i as i64),
                end: Flicks::from_millis(2_000 + 400 * i as i64 + 350),
            })
            .collect()
    }

    fn texts(a: &Alignment) -> Vec<&str> {
        a.cues.iter().map(|c| c.word.as_str()).collect()
    }

    const LENGTH: Flicks = Flicks::from_millis(8_000);

    #[test]
    fn matching_words_show_the_script_text_with_the_heard_timing() {
        let a = align_to_script(
            "Every battery, today.",
            &heard(&["every", "battery", "today"]),
            LENGTH,
        );
        assert_eq!(texts(&a), ["Every", "battery,", "today."]);
        assert!(a.mismatches.is_empty(), "{:?}", a.mismatches);
        assert_eq!(a.cues[1].start, Flicks::from_millis(2_400));
        assert_eq!(a.cues[1].end, Flicks::from_millis(2_750));
        assert!((a.similarity - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_word_heard_wrongly_is_reported_and_the_script_word_is_shown() {
        // Marathi: "to leak" heard as "to burn", one letter apart.
        let a = align_to_script(
            "गळण्यासाठी द्रव नाही",
            &heard(&["जळण्यासाठी", "द्रव", "नाही"]),
            LENGTH,
        );
        assert_eq!(texts(&a), ["गळण्यासाठी", "द्रव", "नाही"]);
        assert_eq!(
            a.mismatches,
            [Mismatch::Changed {
                script: "गळण्यासाठी".into(),
                heard: "जळण्यासाठी".into(),
                number: false
            }]
        );
        assert_eq!(a.cues[0].start, Flicks::from_millis(2_000));
    }

    #[test]
    fn words_never_heard_are_reported_and_given_time_before_the_first_heard_word() {
        let a = align_to_script(
            "सॉलिड-स्टेट सेल्स त्या द्रवाच्या जागी",
            &heard(&["त्या", "द्रवाच्या", "जागी"]),
            LENGTH,
        );
        assert_eq!(texts(&a), ["सॉलिड-स्टेट", "सेल्स", "त्या", "द्रवाच्या", "जागी"]);
        let missing: Vec<&str> = a
            .mismatches
            .iter()
            .filter_map(|m| match m {
                Mismatch::Missing { word } => Some(word.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(missing, ["सॉलिड", "स्टेट", "सेल्स"]);
        assert!(a.cues[0].start >= Flicks::ZERO && a.cues[1].end <= Flicks::from_millis(2_000));
        assert!(a.cues.windows(2).all(|w| w[0].end <= w[1].start));
    }

    #[test]
    fn a_hyphenated_word_heard_as_two_words_is_one_caption_word() {
        let a = align_to_script(
            "Solid-state cells",
            &heard(&["solid", "state", "cells"]),
            LENGTH,
        );
        assert_eq!(texts(&a), ["Solid-state", "cells"]);
        assert!(a.mismatches.is_empty(), "{:?}", a.mismatches);
        assert_eq!(a.cues[0].start, Flicks::from_millis(2_000));
        assert_eq!(a.cues[0].end, Flicks::from_millis(2_750));
    }

    #[test]
    fn an_extra_heard_word_is_reported_and_not_shown() {
        let a = align_to_script(
            "pack more energy",
            &heard(&["pack", "much", "more", "energy"]),
            LENGTH,
        );
        assert_eq!(texts(&a), ["pack", "more", "energy"]);
        assert_eq!(
            a.mismatches,
            [Mismatch::Extra {
                heard: "much".into()
            }]
        );
    }

    #[test]
    fn a_changed_number_is_marked_as_a_number() {
        let a = align_to_script(
            "about 450 watt hours",
            &heard(&["about", "540", "watt", "hours"]),
            LENGTH,
        );
        assert_eq!(
            a.mismatches,
            [Mismatch::Changed {
                script: "450".into(),
                heard: "540".into(),
                number: true
            }]
        );
    }

    #[test]
    fn spelling_variants_of_the_same_devanagari_word_match() {
        // Nukta, chandrabindu and joiners do not change which word it is.
        let a = align_to_script("ज़रूर यहाँ है।", &heard(&["जरूर", "यहां", "है"]), LENGTH);
        assert!(a.mismatches.is_empty(), "{:?}", a.mismatches);
        assert_eq!(texts(&a), ["ज़रूर", "यहाँ", "है।"]);
    }

    #[test]
    fn an_ordinary_small_change_is_one_mismatch_and_nothing_else() {
        let a = align_to_script(
            "cells replace that liquid",
            &heard(&["cells", "replaced", "that", "liquid"]),
            LENGTH,
        );
        assert_eq!(a.mismatches.len(), 1);
        assert!(a.similarity > 0.8 && a.similarity < 1.0, "{}", a.similarity);
    }

    #[test]
    fn a_word_written_joined_but_heard_as_two_is_not_a_difference() {
        // Marathi "जळण्यासाठीही" is "जळण्यासाठी" + "ही"; transcribers often split it.
        let a = align_to_script(
            "जळण्यासाठीही कमी",
            &heard(&["जळण्यासाठी", "ही", "कमी"]),
            LENGTH,
        );
        assert!(a.mismatches.is_empty(), "{:?}", a.mismatches);
        assert_eq!(texts(&a), ["जळण्यासाठीही", "कमी"]);
        assert_eq!(a.cues[0].start, Flicks::from_millis(2_000));
        assert_eq!(a.cues[0].end, Flicks::from_millis(2_750));
    }

    #[test]
    fn two_script_words_heard_as_one_joined_word_are_not_a_difference() {
        let a = align_to_script("note book now", &heard(&["notebook", "now"]), LENGTH);
        assert!(a.mismatches.is_empty(), "{:?}", a.mismatches);
        assert_eq!(texts(&a), ["note", "book", "now"]);
        assert!(a.cues.windows(2).all(|w| w[0].end <= w[1].start));
    }

    #[test]
    fn nothing_heard_gives_no_cues_so_the_caller_can_estimate() {
        let a = align_to_script("some words", &[], LENGTH);
        assert!(a.cues.is_empty());
    }
}
