//! Hindi written in Roman letters, the everyday way (Hinglish captions): not a scholarly
//! transliteration. The letters, the vowel signs and a list of words with fixed spellings come from
//! data (`data/hinglish.toml`); this file only applies them.
//!
//! Only Devanagari letters are changed, so an English word is left as it is. A Devanagari word is
//! split into syllables (a consonant or a cluster of consonants joined by a virama, with its vowel),
//! and the inherent "a" that is not said is dropped: at the end of a word (कमल: kamal) and between
//! two sounded vowels (करना: karna). Everything else passes through.

use std::collections::HashMap;

/// The rules, as read from the data file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RomanTable {
    /// Consonants, each with no vowel: क is "k".
    pub consonants: HashMap<char, String>,
    /// Letter sequences that read as one consonant: ज्ञ is "gy", ज़ (ज with a nukta) is "z".
    pub clusters: Vec<(String, String)>,
    /// Vowels written as letters of their own: आ is "aa".
    pub vowels: HashMap<char, String>,
    /// Vowel signs on a consonant: ा is "a".
    pub signs: HashMap<char, String>,
    /// Nasal and other marks after a syllable: ं is "n", ः is "h".
    pub marks: HashMap<char, String>,
    /// Punctuation and digits: । is ".", ४ is "4".
    pub others: HashMap<char, String>,
    /// A vowel letter written differently after a syllable that ends in an "i" sound: ए is "ye".
    pub after_i: HashMap<char, String>,
    /// Whole words with a fixed spelling: है is "hai".
    pub words: HashMap<String, String>,
}

/// One syllable: its consonants in Roman letters (empty for a vowel written on its own), its vowel,
/// whether that vowel is the inherent "a" (which may be dropped), and the marks after it.
struct Syllable {
    consonants: String,
    /// How many consonants start it (two or more is a conjunct, such as क्ष).
    joined: usize,
    vowel: Option<String>,
    inherent: bool,
    marks: String,
}

const VIRAMA: char = '\u{094D}';

fn is_devanagari(c: char) -> bool {
    ('\u{0900}'..='\u{097F}').contains(&c)
}

/// The consonant at the start of `chars`, and how many characters it took.
fn consonant_at(chars: &[char], table: &RomanTable) -> Option<(String, usize)> {
    for (cluster, roman) in &table.clusters {
        let letters: Vec<char> = cluster.chars().collect();
        if chars.starts_with(&letters) {
            return Some((roman.clone(), letters.len()));
        }
    }
    chars
        .first()
        .and_then(|c| table.consonants.get(c))
        .map(|roman| (roman.clone(), 1))
}

/// A run of Devanagari letters, as syllables.
fn syllables(chars: &[char], table: &RomanTable) -> Vec<Syllable> {
    let mut out: Vec<Syllable> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if let Some((mut consonants, used)) = consonant_at(&chars[i..], table) {
            i += used;
            // A cluster from the table (ज्ञ, क्ष) is already two consonants.
            let mut joined = if used > 1 && chars[i - used + 1..i].contains(&VIRAMA) {
                2
            } else {
                1
            };
            let mut vowel = Some("a".to_string());
            let mut inherent = true;
            // Consonants joined by a virama are one cluster; a virama at the end means no vowel.
            while chars.get(i) == Some(&VIRAMA) {
                i += 1;
                match consonant_at(&chars[i..], table) {
                    Some((next, used)) => {
                        consonants.push_str(&next);
                        joined += 1;
                        i += used;
                    }
                    None => {
                        vowel = None;
                        inherent = false;
                        break;
                    }
                }
            }
            if let Some(sign) = chars.get(i).and_then(|c| table.signs.get(c)) {
                vowel = Some(sign.clone());
                inherent = false;
                i += 1;
            }
            out.push(Syllable {
                consonants,
                joined,
                vowel,
                inherent,
                marks: String::new(),
            });
        } else if let Some(roman) = table.vowels.get(&chars[i]) {
            let after_i = out
                .last()
                .and_then(|s| s.vowel.as_deref())
                .is_some_and(|v| v.ends_with('i'));
            let roman = match table.after_i.get(&chars[i]) {
                Some(glide) if after_i => glide.clone(),
                _ => roman.clone(),
            };
            out.push(Syllable {
                consonants: String::new(),
                joined: 0,
                vowel: Some(roman),
                inherent: false,
                marks: String::new(),
            });
            i += 1;
        } else if let Some(mark) = table.marks.get(&chars[i]) {
            match out.last_mut() {
                Some(last) => last.marks.push_str(mark),
                None => out.push(Syllable {
                    consonants: mark.clone(),
                    joined: 0,
                    vowel: None,
                    inherent: false,
                    marks: String::new(),
                }),
            }
            i += 1;
        } else {
            // A Devanagari character the table does not know: kept as it is.
            out.push(Syllable {
                consonants: chars[i].to_string(),
                joined: 0,
                vowel: None,
                inherent: false,
                marks: String::new(),
            });
            i += 1;
        }
    }
    out
}

/// The syllables in Roman letters, with the inherent "a" dropped where it is not said: at the end of
/// a word of more than one syllable, and between two sounded vowels, from the right, unless the next
/// syllable starts with joined consonants (सुरक्षित: surakshit, not surkshit).
fn spell(mut parts: Vec<Syllable>) -> String {
    let sounded = |s: &Syllable| s.vowel.is_some();
    let droppable = |s: &Syllable| s.inherent && s.marks.is_empty();
    let n = parts.len();
    if n > 1 && droppable(&parts[n - 1]) {
        parts[n - 1].vowel = None;
    }
    for i in (1..n.saturating_sub(1)).rev() {
        if droppable(&parts[i])
            && sounded(&parts[i - 1])
            && sounded(&parts[i + 1])
            && parts[i + 1].joined < 2
        {
            parts[i].vowel = None;
        }
    }
    parts
        .into_iter()
        .map(|s| format!("{}{}{}", s.consonants, s.vowel.unwrap_or_default(), s.marks))
        .collect()
}

/// One word in Roman letters. `fixed` (a project's own spellings) wins over the table's words. Only
/// Devanagari letters are changed: an English word, and anything around the Devanagari letters
/// (punctuation, a hyphen, digits), is kept, with Devanagari digits and the danda made Roman.
pub fn romanize_word(word: &str, table: &RomanTable, fixed: &HashMap<String, String>) -> String {
    let chars: Vec<char> = word.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let letter = |c: char| is_devanagari(c) && !table.others.contains_key(&c);
        if letter(chars[i]) {
            let start = i;
            while i < chars.len() && letter(chars[i]) {
                i += 1;
            }
            let run: String = chars[start..i].iter().collect();
            match fixed.get(&run).or_else(|| table.words.get(&run)) {
                Some(spelling) => out.push_str(spelling),
                None => out.push_str(&spell(syllables(&chars[start..i], table))),
            }
        } else {
            match table.others.get(&chars[i]) {
                Some(roman) => out.push_str(roman),
                None => out.push(chars[i]),
            }
            i += 1;
        }
    }
    out
}

/// A line of words, each romanized, spaces kept.
pub fn romanize_text(text: &str, table: &RomanTable, fixed: &HashMap<String, String>) -> String {
    text.split(' ')
        .map(|w| romanize_word(w, table, fixed))
        .collect::<Vec<_>>()
        .join(" ")
}
