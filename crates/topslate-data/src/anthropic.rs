//! Anthropic's address, models and prices (`data/providers/anthropic.toml`).

use topslate_core::Micros;

use crate::{DataError, TextModel, check_base_url};

const FILE: &str = "data/providers/anthropic.toml";

fn invalid(reason: impl Into<String>) -> DataError {
    DataError::Invalid {
        file: FILE,
        reason: reason.into(),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnthropicFile {
    /// `https`, ending in a slash.
    pub base_url: String,
    /// The Keychain name the key is kept under.
    pub key_name: String,
    /// Sent with every request.
    pub api_version: String,
    pub read_on: String,
    /// The most one answer may hold.
    pub max_tokens: u32,
    /// The first is the default.
    pub models: Vec<TextModel>,
}

pub fn parse_anthropic(text: &str) -> Result<AnthropicFile, DataError> {
    let table: toml::Table = text
        .parse()
        .map_err(|e: toml::de::Error| invalid(format!("not valid TOML: {e} (anthropic file)")))?;
    let text_of = |t: &toml::Table, key: &str, what: &str| -> Result<String, DataError> {
        t.get(key)
            .and_then(toml::Value::as_str)
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_string)
            .ok_or_else(|| invalid(format!("{what}: `{key}` must be a non-empty text value")))
    };
    let whole =
        |t: &toml::Table, key: &str, what: &str, low: i64, high: i64| -> Result<u32, DataError> {
            t.get(key)
                .and_then(toml::Value::as_integer)
                .filter(|n| (low..=high).contains(n))
                .and_then(|n| u32::try_from(n).ok())
                .ok_or_else(|| {
                    invalid(format!(
                        "{what}: `{key}` must be a whole number from {low} to {high}"
                    ))
                })
        };
    let base_url = text_of(&table, "base_url", "the file")?;
    check_base_url(&base_url).map_err(invalid)?;
    if !base_url.starts_with("https://") {
        return Err(invalid(format!(
            "`{base_url}` must be https: a key is sent there"
        )));
    }
    let mut models: Vec<TextModel> = Vec::new();
    for entry in table
        .get("model")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
    {
        let entry = entry
            .as_table()
            .ok_or_else(|| invalid("each [[model]] must be a table"))?;
        let name = text_of(entry, "model", "a model")?;
        let what = format!("model `{name}`");
        if models.iter().any(|m| m.model == name) {
            return Err(invalid(format!("{what}: listed twice")));
        }
        let price = |key: &str| -> Result<Micros, DataError> {
            let raw = text_of(entry, key, &what)?;
            Micros::from_dollars(&raw).ok_or_else(|| {
                invalid(format!(
                    "{what}: `{key}` = \"{raw}\" is not a price in dollars (never negative)"
                ))
            })
        };
        models.push(TextModel {
            model: name,
            price_in_per_million: price("price_in_per_million")?,
            price_out_per_million: price("price_out_per_million")?,
            seconds: whole(entry, "seconds", &what, 1, 3600)?,
            requests_per_minute: whole(entry, "requests_per_minute", &what, 0, 1_000_000)?,
            research_output_tokens: 2_000,
            script_output_tokens: 4_000,
        });
    }
    if models.is_empty() {
        return Err(invalid("at least one [[model]] is needed"));
    }
    Ok(AnthropicFile {
        base_url,
        key_name: text_of(&table, "key_name", "the file")?,
        api_version: text_of(&table, "api_version", "the file")?,
        read_on: text_of(&table, "read_on", "the file")?,
        max_tokens: whole(&table, "max_tokens", "the file", 256, 128_000)?,
        models,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const RAW: &str = include_str!("../../../data/providers/anthropic.toml");

    fn refused(text: &str, word: &str) {
        let error = parse_anthropic(text)
            .expect_err("should be refused")
            .to_string();
        assert!(error.contains(word), "{error}");
    }

    #[test]
    fn the_shipped_file_names_the_address_the_version_the_key_and_three_priced_models() {
        let file = parse_anthropic(RAW).unwrap();
        assert_eq!(file.base_url, "https://api.anthropic.com/");
        assert_eq!(file.key_name, "anthropic_api_key");
        assert_eq!(file.api_version, "2026-10-21");
        assert_eq!(file.max_tokens, 8192);
        let names: Vec<&str> = file.models.iter().map(|m| m.model.as_str()).collect();
        assert_eq!(
            names,
            ["claude-sonnet-5-5", "claude-haiku-5-5", "claude-opus-5-5"]
        );
        assert_eq!(file.models[0].price_in_per_million, Micros(2_000_000));
        assert_eq!(file.models[0].price_out_per_million, Micros(10_000_000));
        // The dearer Haiku price, so a cost is never under-counted.
        assert_eq!(file.models[1].price_out_per_million, Micros(2_500_000));
        assert_eq!(crate::load().unwrap().anthropic, file);
    }

    #[test]
    fn a_file_that_could_send_the_key_somewhere_else_or_cost_too_little_is_refused() {
        refused(
            &RAW.replace("https://api.anthropic.com/", "http://api.anthropic.com/"),
            "https",
        );
        refused(
            &RAW.replace("https://api.anthropic.com/", "https://api.anthropic.com"),
            "slash",
        );
        refused(
            &RAW.replace(
                "https://api.anthropic.com/",
                "https://user:pw@api.anthropic.com/",
            ),
            "name and password",
        );
        refused(
            &RAW.replace("key_name = \"anthropic_api_key\"\n", ""),
            "key_name",
        );
        refused(
            &RAW.replace("api_version = \"2026-10-21\"", "api_version = \"\""),
            "api_version",
        );
        refused(
            &RAW.replace("max_tokens = 8192", "max_tokens = 10"),
            "max_tokens",
        );
        refused(
            &RAW.replace("max_tokens = 8192", "max_tokens = 9999999"),
            "max_tokens",
        );
        refused(
            &RAW.replace(
                "price_out_per_million = \"10.00\"",
                "price_out_per_million = \"-1\"",
            ),
            "price_out_per_million",
        );
        refused(
            &RAW.replace("claude-haiku-5-5", "claude-sonnet-5-5"),
            "twice",
        );
        refused(&RAW[..RAW.find("[[model]]").unwrap()], "model");
        refused("name = [", "anthropic");
    }
}
