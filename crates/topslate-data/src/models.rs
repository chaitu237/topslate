//! The model registry (`data/models.toml`): each local model's licence, size and hash.

use crate::DataError;

const FILE: &str = "data/models.toml";

fn invalid(reason: impl Into<String>) -> DataError {
    DataError::Invalid {
        file: FILE,
        reason: reason.into(),
    }
}

/// One registered model file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelEntry {
    pub name: String,
    /// `speech`, `transcribe`, `text` or `pictures`.
    pub purpose: String,
    pub languages: Vec<String>,
    /// The SPDX name of the licence.
    pub licence: String,
    /// The page the licence was read on, and the day.
    pub licence_url: String,
    pub licence_read: String,
    /// Whether the publisher asks for an account or an agreement before the file can be had.
    pub gated: bool,
    pub bytes: u64,
    /// 64 lower-case hex digits.
    pub sha256: String,
    /// Where a person gets the file.
    pub get: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModelRegistry {
    pub models: Vec<ModelEntry>,
}

impl ModelRegistry {
    /// The entry for a file with this SHA-256, in any letter case.
    pub fn by_hash(&self, sha256: &str) -> Option<&ModelEntry> {
        let wanted = sha256.to_ascii_lowercase();
        self.models.iter().find(|m| m.sha256 == wanted)
    }
}

fn plain(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 60
        && !name.starts_with('-')
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '.'))
}

/// A date written `YYYY-MM-DD`, with a month and a day that exist in some year.
fn is_date(text: &str) -> bool {
    let parts: Vec<&str> = text.split('-').collect();
    let [year, month, day] = parts.as_slice() else {
        return false;
    };
    let number = |t: &str, digits: usize| {
        (t.len() == digits && t.chars().all(|c| c.is_ascii_digit()))
            .then(|| t.parse::<u32>().ok())
            .flatten()
    };
    matches!(
        (number(year, 4), number(month, 2), number(day, 2)),
        (Some(2000..=2100), Some(1..=12), Some(1..=31))
    )
}

/// A licence whose name says it is not for commercial use (the Creative Commons "NC" family).
fn non_commercial(licence: &str) -> bool {
    let name = licence.to_ascii_lowercase();
    name.split(['-', '_', ' ']).any(|part| part == "nc") || name.contains("noncommercial")
}

pub fn parse_models(text: &str) -> Result<ModelRegistry, DataError> {
    let table: toml::Table = text
        .parse()
        .map_err(|e: toml::de::Error| invalid(format!("not valid TOML: {e} (model registry)")))?;
    let entries = table
        .get("model")
        .and_then(toml::Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let mut models: Vec<ModelEntry> = Vec::new();
    for entry in entries {
        let entry = entry
            .as_table()
            .ok_or_else(|| invalid("each [[model]] must be a table"))?;
        let name = entry
            .get("name")
            .and_then(toml::Value::as_str)
            .filter(|n| plain(n))
            .ok_or_else(|| {
                invalid("each model needs a `name` of lower-case letters, digits, `-` and `.`")
            })?
            .to_string();
        let bad = |what: &str| invalid(format!("model `{name}`: {what}"));
        let text_of = |key: &str| {
            entry
                .get(key)
                .and_then(toml::Value::as_str)
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .map(str::to_string)
        };
        let purpose = text_of("purpose")
            .filter(|p| ["speech", "transcribe", "text", "pictures"].contains(&p.as_str()))
            .ok_or_else(|| bad("`purpose` must be speech, transcribe, text or pictures"))?;
        let languages = match entry.get("languages") {
            None => Vec::new(),
            Some(value) => value
                .as_array()
                .and_then(|list| {
                    list.iter()
                        .map(|l| l.as_str().filter(|l| plain(l)).map(str::to_string))
                        .collect::<Option<Vec<String>>>()
                })
                .ok_or_else(|| bad("`languages` must be a list of language codes"))?,
        };
        let licence = text_of("licence")
            .ok_or_else(|| bad("`licence` must be the SPDX name of its licence"))?;
        let licence_url = text_of("licence_url")
            .filter(|u| u.starts_with("https://") && u.len() > "https://".len())
            .ok_or_else(|| bad("`licence_url` must be the https page the licence was read on"))?;
        let licence_read = text_of("licence_read")
            .filter(|d| is_date(d))
            .ok_or_else(|| {
                bad("`licence_read` must be the day the licence was read, as YYYY-MM-DD")
            })?;
        let commercial = entry.get("commercial_use").and_then(toml::Value::as_bool);
        if commercial != Some(true) || non_commercial(&licence) {
            return Err(bad(
                "a model is registered only if its licence allows commercial use (`commercial_use = true`, and not a non-commercial licence)",
            ));
        }
        let gated = entry
            .get("gated")
            .and_then(toml::Value::as_bool)
            .ok_or_else(|| bad("`gated` must be true or false"))?;
        let bytes = entry
            .get("bytes")
            .and_then(toml::Value::as_integer)
            .and_then(|n| u64::try_from(n).ok())
            .filter(|n| *n > 0)
            .ok_or_else(|| bad("`bytes` must be the size of the file, above 0"))?;
        let sha256 = text_of("sha256")
            .filter(|h| {
                h.len() == 64
                    && h.chars()
                        .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
            })
            .ok_or_else(|| bad("`sha256` must be 64 lower-case hex digits"))?;
        let get =
            text_of("get").ok_or_else(|| bad("`get` must say where a person gets the file"))?;
        if models.iter().any(|m| m.name == name) {
            return Err(invalid(format!("the model `{name}` is listed twice")));
        }
        if let Some(other) = models.iter().find(|m| m.sha256 == sha256) {
            return Err(invalid(format!(
                "the same file is listed twice, as `{}` and `{name}`",
                other.name
            )));
        }
        models.push(ModelEntry {
            name,
            purpose,
            languages,
            licence,
            licence_url,
            licence_read,
            gated,
            bytes,
            sha256,
            get,
        });
    }
    Ok(ModelRegistry { models })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHIPPED: &str = include_str!("../../../data/models.toml");
    const HASH: &str = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";

    fn one() -> String {
        format!(
            r#"
[[model]]
name = "example-voice"
purpose = "speech"
languages = ["hi", "mr"]
licence = "Apache-2.0"
licence_url = "https://example.org/model/LICENSE"
licence_read = "2026-11-14"
commercial_use = true
gated = false
bytes = 1234
sha256 = "{HASH}"
get = "Download example-voice.onnx from example.org."
"#
        )
    }

    fn refused(text: &str, word: &str) {
        let error = parse_models(text)
            .expect_err("should be refused")
            .to_string();
        assert!(error.contains(word), "{error}");
    }

    #[test]
    fn the_shipped_registry_holds_only_the_models_whose_pages_were_read() {
        // F3 (2026-11-15): whisper.cpp's small model, read on its own page; downloaded with the
        // owner's yes and its hash checked against the page's.
        let registry = parse_models(SHIPPED).unwrap();
        let names: Vec<&str> = registry.models.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(
            names,
            ["whisper-ggml-small", "indic-parler-tts", "qwen3-8b-q4-k-m"]
        );
        let qwen = &registry.models[2];
        assert_eq!(
            (qwen.purpose.as_str(), qwen.licence.as_str()),
            ("text", "Apache-2.0")
        );
        assert_eq!(qwen.bytes, 5_027_783_488);
        let parler = &registry.models[1];
        assert_eq!(
            (parler.purpose.as_str(), parler.licence.as_str()),
            ("speech", "Apache-2.0")
        );
        assert!(parler.gated);
        assert_eq!(parler.bytes, 3_751_321_772);
        let small = &registry.models[0];
        assert_eq!(small.purpose, "transcribe");
        assert_eq!(small.licence, "MIT");
        assert_eq!(small.bytes, 487_601_967);
        assert_eq!(
            small.sha256,
            "1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b"
        );
        assert!(!small.gated);
        assert_eq!(crate::load().unwrap().models, registry);
    }

    #[test]
    fn an_entry_is_read_whole_and_found_by_its_hash() {
        let registry = parse_models(&one()).unwrap();
        let model = &registry.models[0];
        assert_eq!(model.name, "example-voice");
        assert_eq!(model.purpose, "speech");
        assert_eq!(model.languages, ["hi", "mr"]);
        assert_eq!(model.licence, "Apache-2.0");
        assert_eq!(model.licence_read, "2026-11-14");
        assert!(!model.gated);
        assert_eq!(model.bytes, 1234);
        assert_eq!(registry.by_hash(HASH), Some(model));
        assert_eq!(registry.by_hash(&HASH.to_uppercase()), Some(model));
        assert_eq!(registry.by_hash(&HASH.replace('9', "8")), None);
    }

    #[test]
    fn an_entry_without_a_licence_a_size_or_a_hash_does_not_load() {
        let text = one();
        refused(&text.replace("licence = \"Apache-2.0\"\n", ""), "licence");
        refused(
            &text.replace("licence = \"Apache-2.0\"", "licence = \"\""),
            "licence",
        );
        refused(&text.replace("bytes = 1234\n", ""), "bytes");
        refused(&text.replace("bytes = 1234", "bytes = 0"), "bytes");
        refused(
            &text.replace(&format!("sha256 = \"{HASH}\"\n"), ""),
            "sha256",
        );
        refused(&text.replace(HASH, "abc123"), "sha256");
        refused(&text.replace(HASH, &HASH.replace('9', "g")), "sha256");
        // Where the licence was read, and when, are part of the entry.
        refused(
            &text.replace("licence_url = \"https://example.org/model/LICENSE\"\n", ""),
            "licence_url",
        );
        refused(
            &text.replace("https://example.org/model/LICENSE", "example.org"),
            "licence_url",
        );
        refused(
            &text.replace("licence_read = \"2026-11-14\"", "licence_read = \"today\""),
            "licence_read",
        );
        refused(
            &text.replace(
                "licence_read = \"2026-11-14\"",
                "licence_read = \"2026-13-40\"",
            ),
            "licence_read",
        );
        refused(
            &text.replace(
                "get = \"Download example-voice.onnx from example.org.\"",
                "get = \"\"",
            ),
            "get",
        );
        refused(&text.replace("gated = false\n", ""), "gated");
        refused(
            &text.replace("purpose = \"speech\"", "purpose = \"singing\""),
            "purpose",
        );
        refused(
            &text.replace("name = \"example-voice\"", "name = \"Example Voice\""),
            "name",
        );
        refused("not toml [", "model");
    }

    #[test]
    fn a_model_that_may_not_be_used_commercially_is_not_registered() {
        let text = one();
        refused(
            &text.replace("commercial_use = true", "commercial_use = false"),
            "commercial",
        );
        refused(&text.replace("commercial_use = true\n", ""), "commercial");
        // Saying yes does not make a non-commercial licence usable.
        for licence in ["CC-BY-NC-4.0", "CC-BY-NC-SA-4.0", "cc-by-nc-nd-4.0"] {
            refused(&text.replace("Apache-2.0", licence), "commercial");
        }
    }

    #[test]
    fn a_name_or_a_hash_listed_twice_is_refused() {
        let text = one();
        refused(&format!("{text}{text}"), "twice");
        let other_name = text.replace("example-voice", "other-voice");
        refused(&format!("{text}{other_name}"), "twice");
        let other = other_name.replace(HASH, &HASH.replace('9', "a"));
        assert_eq!(
            parse_models(&format!("{text}{other}"))
                .unwrap()
                .models
                .len(),
            2
        );
    }
}
