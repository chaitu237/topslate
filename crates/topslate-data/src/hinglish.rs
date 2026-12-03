//! The Hinglish rules (`data/hinglish.toml`), read into `topslate_core::hinglish::RomanTable`.

use std::collections::HashMap;

use topslate_core::hinglish::RomanTable;

use crate::DataError;

const FILE: &str = "data/hinglish.toml";

fn invalid(reason: impl Into<String>) -> DataError {
    DataError::Invalid {
        file: FILE,
        reason: reason.into(),
    }
}

/// A `[section]` of `key = "text"` pairs.
fn pairs(table: &toml::Table, section: &str) -> Result<Vec<(String, String)>, DataError> {
    let Some(value) = table.get(section) else {
        return Err(invalid(format!("the `[{section}]` section is missing")));
    };
    let entries = value
        .as_table()
        .ok_or_else(|| invalid(format!("`{section}` must be a section")))?;
    entries
        .iter()
        .map(|(key, value)| {
            let text = value
                .as_str()
                .ok_or_else(|| invalid(format!("{section}: `{key}` must be text")))?;
            if key.is_empty() {
                return Err(invalid(format!("{section}: an empty key")));
            }
            Ok((key.clone(), text.to_string()))
        })
        .collect()
}

/// Single characters only (`[vowels]`, `[signs]`, `[marks]`, `[others]`).
fn chars(table: &toml::Table, section: &str) -> Result<HashMap<char, String>, DataError> {
    pairs(table, section)?
        .into_iter()
        .map(|(key, text)| {
            let mut letters = key.chars();
            match (letters.next(), letters.next()) {
                (Some(c), None) => Ok((c, text)),
                _ => Err(invalid(format!("{section}: `{key}` must be one character"))),
            }
        })
        .collect()
}

/// A project's own spellings (`hinglish.toml` in the project folder): a `[words]` section only.
pub fn parse_spellings(text: &str) -> Result<HashMap<String, String>, String> {
    let table: toml::Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
    let mut words = HashMap::new();
    for (section, value) in &table {
        if section != "words" {
            return Err(format!(
                "only a `[words]` section is allowed, not `[{section}]`"
            ));
        }
        let entries = value.as_table().ok_or("`words` must be a section")?;
        for (word, spelling) in entries {
            let spelling = spelling
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| format!("`{word}` must have a spelling"))?;
            words.insert(word.clone(), spelling.to_string());
        }
    }
    Ok(words)
}

pub fn parse_hinglish(text: &str) -> Result<RomanTable, DataError> {
    let table: toml::Table = text
        .parse()
        .map_err(|e: toml::de::Error| invalid(format!("not valid TOML: {e} (hinglish)")))?;
    let mut consonants = HashMap::new();
    // A key of more than one character (a letter written with a separate nukta sign) is a cluster.
    let mut clusters = pairs(&table, "clusters")?;
    for (key, roman) in pairs(&table, "consonants")? {
        if roman.is_empty() || !roman.chars().all(|c| c.is_ascii_lowercase()) {
            return Err(invalid(format!(
                "consonants: `{key}` must be lower-case Roman letters"
            )));
        }
        let mut letters = key.chars();
        match (letters.next(), letters.next()) {
            (Some(c), None) => {
                consonants.insert(c, roman);
            }
            _ => clusters.push((key, roman)),
        }
    }
    // The longest first, so ज्ञ is found before ज.
    clusters.sort_by(|a, b| {
        b.0.chars()
            .count()
            .cmp(&a.0.chars().count())
            .then(a.0.cmp(&b.0))
    });
    clusters.dedup_by(|a, b| a.0 == b.0);
    let words: HashMap<String, String> = pairs(&table, "words")?.into_iter().collect();
    for (word, spelling) in &words {
        if spelling.trim().is_empty() || word.chars().any(char::is_whitespace) {
            return Err(invalid(format!(
                "words: `{word}` must be one word with a spelling"
            )));
        }
    }
    Ok(RomanTable {
        consonants,
        clusters,
        vowels: chars(&table, "vowels")?,
        signs: chars(&table, "signs")?,
        marks: chars(&table, "marks")?,
        others: chars(&table, "others")?,
        after_i: chars(&table, "after_i")?,
        words,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use topslate_core::hinglish::{romanize_text, romanize_word};

    const RAW: &str = include_str!("../../../data/hinglish.toml");

    fn table() -> RomanTable {
        parse_hinglish(RAW).unwrap()
    }

    /// Forty-one common words and the everyday spelling expected (written by an agent, checked by the
    /// owner). They cover the dropped final "a", the dropped middle "a", conjuncts, nasal marks, the
    /// nukta, and words with a fixed spelling.
    const WORDS: [(&str, &str); 41] = [
        ("है", "hai"),
        ("हैं", "hain"),
        ("में", "mein"),
        ("नहीं", "nahin"),
        ("मैं", "main"),
        ("क्या", "kya"),
        ("और", "aur"),
        ("की", "ki"),
        ("का", "ka"),
        ("को", "ko"),
        ("से", "se"),
        ("पर", "par"),
        ("भी", "bhi"),
        ("हम", "hum"),
        ("आप", "aap"),
        ("एक", "ek"),
        ("आज", "aaj"),
        ("करना", "karna"),
        ("समझना", "samajhna"),
        ("अपना", "apna"),
        ("बचपन", "bachpan"),
        ("कमल", "kamal"),
        ("घर", "ghar"),
        ("पानी", "pani"),
        ("बारिश", "barish"),
        ("छत", "chhat"),
        ("गर्मी", "garmi"),
        ("दुनिया", "duniya"),
        ("बहुत", "bahut"),
        ("अच्छा", "accha"),
        ("सुरक्षित", "surakshit"),
        ("ज्ञान", "gyan"),
        ("ज़्यादा", "zyada"),
        ("फ़ोन", "phone"),
        ("चाँद", "chand"),
        ("हिंदी", "hindi"),
        ("नमः", "namah"),
        ("भारत", "bharat"),
        ("मराठी", "marathi"),
        ("टंकी", "tanki"),
        // One syllable: its "a" is said.
        ("न", "na"),
    ];

    /// Five sentences, as a whole.
    const SENTENCES: [(&str, &str); 5] = [
        (
            "आज हर लिथियम-आयन बैटरी एक ज्वलनशील तरल से होकर गुज़रती है।",
            "aaj har lithium-aayan battery ek jvalanshil taral se hokar guzarti hai.",
        ),
        (
            "पानी बचाने के लिए छत पर एक टंकी लगाइए।",
            "pani bachane ke liye chhat par ek tanki lagaiye.",
        ),
        (
            "इस नई solid-state technology से फ़ोन दस मिनट में चार्ज हो सकता है।",
            "is nai solid-state technology se phone das minute mein charge ho sakta hai.",
        ),
        (
            "बारिश का पानी हर साल हमारी छतों पर गिरता है।",
            "barish ka pani har sal hamari chhaton par girta hai.",
        ),
        (
            "भारत में बहुत से लोग हिंदी और मराठी दोनों बोलते हैं।",
            "bharat mein bahut se log hindi aur marathi donon bolte hain.",
        ),
    ];

    #[test]
    fn forty_common_words_come_out_in_their_everyday_spelling() {
        let table = table();
        let none = HashMap::new();
        let wrong: Vec<String> = WORDS
            .iter()
            .filter_map(|(hindi, roman)| {
                let got = romanize_word(hindi, &table, &none);
                (got != *roman).then(|| format!("{hindi}: expected {roman}, got {got}"))
            })
            .collect();
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn five_sentences_come_out_whole_with_english_words_left_alone_and_the_word_count_kept() {
        let table = table();
        let none = HashMap::new();
        for (hindi, roman) in SENTENCES {
            let got = romanize_text(hindi, &table, &none);
            assert_eq!(got, roman);
            assert_eq!(got.split(' ').count(), hindi.split(' ').count());
        }
    }

    #[test]
    fn a_projects_own_spelling_wins_and_other_scripts_pass_through() {
        let table = table();
        let fixed: HashMap<String, String> = [("बैटरी".to_string(), "batri".to_string())]
            .into_iter()
            .collect();
        assert_eq!(romanize_word("बैटरी", &table, &fixed), "batri");
        assert_eq!(romanize_word("बैटरी", &table, &HashMap::new()), "battery");
        // Punctuation around a word is kept; Devanagari digits become ASCII ones.
        assert_eq!(romanize_word("(घर),", &table, &HashMap::new()), "(ghar),");
        assert_eq!(romanize_word("२०२६", &table, &HashMap::new()), "2026");
        // Latin words, and another script, are not touched.
        assert_eq!(romanize_word("Wh/kg", &table, &HashMap::new()), "Wh/kg");
        // A word mixing both scripts: only its Devanagari part changes.
        assert_eq!(romanize_word("AI-वाला", &table, &HashMap::new()), "AI-vala");
        assert_eq!(romanize_word("பேட்டரி", &table, &HashMap::new()), "பேட்டரி");
    }

    #[test]
    fn the_longest_cluster_wins_whatever_the_order_in_the_file() {
        // A shorter cluster that starts a longer one, listed first.
        let with_short = RAW.replace("[clusters]\n", "[clusters]\n\"क्\" = \"c\"\n");
        let table = parse_hinglish(&with_short).unwrap();
        assert_eq!(romanize_word("रक्षा", &table, &HashMap::new()), "raksha");
    }

    #[test]
    fn a_file_with_a_bad_entry_is_refused() {
        let refused = |text: String, word: &str| {
            let error = parse_hinglish(&text).unwrap_err().to_string();
            assert!(error.contains(word), "{error}");
        };
        refused(RAW.replace("\"क\" = \"k\"", "\"क\" = \"K\""), "consonants");
        refused(
            RAW.replace("\"ा\" = \"a\"", "\"ाा\" = \"a\""),
            "one character",
        );
        refused(RAW.replace("\"है\" = \"hai\"", "\"है\" = \"\""), "words");
        refused(RAW.replace("[marks]", "[markz]"), "marks");
        refused("not toml [".to_string(), "hinglish");
    }
}
