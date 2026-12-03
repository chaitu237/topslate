//! Text services that speak the OpenAI chat protocol: where to send, and what each model costs.

use topslate_core::Micros;

use crate::{DataError, TextModel};

/// One place to send text requests to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub name: String,
    /// Ends in a slash. `https`, unless the server is on this computer.
    pub base_url: String,
    /// The name the key is kept under in the Keychain; none for a server that needs no key.
    pub key_name: Option<String>,
    pub read_on: String,
    /// The first is the one used when none is chosen.
    pub models: Vec<TextModel>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompatibleFile {
    pub profiles: Vec<Profile>,
}

impl CompatibleFile {
    pub fn profile(&self, name: &str) -> Option<&Profile> {
        self.profiles.iter().find(|p| p.name == name)
    }

    pub fn names(&self) -> Vec<String> {
        self.profiles.iter().map(|p| p.name.clone()).collect()
    }
}

/// Whether `url` is an address a request may go to: https anywhere, or http on this computer only,
/// with no name and password in it and a trailing slash.
pub fn check_base_url(url: &str) -> Result<(), String> {
    let (secure, rest) = match url.split_once("://") {
        Some(("https", rest)) => (true, rest),
        Some(("http", rest)) => (false, rest),
        _ => {
            return Err(format!(
                "`{url}` must start with https:// (or http:// for a server on this computer)"
            ));
        }
    };
    if !url.ends_with('/') {
        return Err(format!("`{url}` must end with a slash"));
    }
    let authority = rest.split('/').next().unwrap_or_default();
    if authority.is_empty() || authority.contains('@') || authority.contains(char::is_whitespace) {
        return Err(format!(
            "`{url}` has no usable host, or has a name and password in it"
        ));
    }
    let host = match authority.strip_prefix('[') {
        Some(inside) => format!("[{}", inside.split(']').next().unwrap_or_default()) + "]",
        None => authority.split(':').next().unwrap_or_default().to_string(),
    };
    let on_this_computer = matches!(host.as_str(), "localhost" | "127.0.0.1" | "[::1]");
    if !secure && !on_this_computer {
        return Err(format!(
            "`{url}` is not https, and only a server on this computer may be reached without it"
        ));
    }
    Ok(())
}

const FILE: &str = "data/providers/openai-compatible.toml";

fn invalid(reason: impl Into<String>) -> DataError {
    DataError::Invalid {
        file: FILE,
        reason: reason.into(),
    }
}

fn text_of(table: &toml::Table, key: &str, what: &str) -> Result<String, DataError> {
    table
        .get(key)
        .and_then(toml::Value::as_str)
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
        .ok_or_else(|| invalid(format!("{what}: `{key}` must be a non-empty text value")))
}

fn price(table: &toml::Table, key: &str, what: &str) -> Result<Micros, DataError> {
    let raw = text_of(table, key, what)?;
    Micros::from_dollars(&raw).ok_or_else(|| {
        invalid(format!(
            "{what}: `{key}` = \"{raw}\" is not a price in dollars (never negative)"
        ))
    })
}

fn whole(table: &toml::Table, key: &str, what: &str, least: i64) -> Result<u32, DataError> {
    table
        .get(key)
        .and_then(toml::Value::as_integer)
        .filter(|n| *n >= least)
        .and_then(|n| u32::try_from(n).ok())
        .ok_or_else(|| {
            invalid(format!(
                "{what}: `{key}` must be a whole number, {least} or more"
            ))
        })
}

fn tokens(table: &toml::Table, key: &str, usual: u32, what: &str) -> Result<u32, DataError> {
    match table.get(key) {
        None => Ok(usual),
        Some(value) => value
            .as_integer()
            .and_then(|n| u32::try_from(n).ok())
            .filter(|n| (1..=200_000).contains(n))
            .ok_or_else(|| {
                invalid(format!(
                    "{what}: `{key}` must be a whole number from 1 to 200000"
                ))
            }),
    }
}

/// A name that can be typed on a command line and used in a file name: lower-case letters,
/// digits and dashes.
fn plain_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

pub fn parse_compatible(text: &str) -> Result<CompatibleFile, DataError> {
    let table: toml::Table = text
        .parse()
        .map_err(|e: toml::de::Error| invalid(e.to_string()))?;
    let entries = table
        .get("profile")
        .and_then(toml::Value::as_array)
        .filter(|a| !a.is_empty())
        .ok_or_else(|| invalid("at least one [[profile]] is needed"))?;
    let mut profiles: Vec<Profile> = Vec::new();
    for entry in entries {
        let entry = entry
            .as_table()
            .ok_or_else(|| invalid("each [[profile]] must be a table"))?;
        let name = text_of(entry, "name", "a profile")?;
        let what = format!("profile `{name}`");
        if !plain_name(&name) {
            return Err(invalid(format!(
                "{what}: the name must be lower-case letters, digits and dashes"
            )));
        }
        if profiles.iter().any(|p| p.name == name) {
            return Err(invalid(format!("the profile `{name}` is listed twice")));
        }
        let base_url = text_of(entry, "base_url", &what)?;
        check_base_url(&base_url).map_err(|why| invalid(format!("{what}: {why}")))?;
        // A key goes with every address that is not on this computer.
        let key_name = match entry.get("key_name") {
            None => None,
            Some(_) => Some(text_of(entry, "key_name", &what)?),
        };
        if key_name.is_none() && !base_url.starts_with("http://") {
            return Err(invalid(format!(
                "{what}: a service on the internet needs a `key_name` (the Keychain name its key is kept under)"
            )));
        }
        let read_on = text_of(entry, "read_on", &what)?;
        let mut models: Vec<TextModel> = Vec::new();
        for model in entry
            .get("model")
            .and_then(toml::Value::as_array)
            .into_iter()
            .flatten()
        {
            let model = model.as_table().ok_or_else(|| {
                invalid(format!("{what}: each [[profile.model]] must be a table"))
            })?;
            let name = text_of(model, "model", &what)?;
            let what = format!("{what}, model `{name}`");
            if models.iter().any(|m| m.model == name) {
                return Err(invalid(format!("{what}: the model is listed twice")));
            }
            models.push(TextModel {
                model: name,
                price_in_per_million: price(model, "price_in_per_million", &what)?,
                price_out_per_million: price(model, "price_out_per_million", &what)?,
                seconds: whole(model, "seconds", &what, 1)?,
                requests_per_minute: whole(model, "requests_per_minute", &what, 0)?,
                research_output_tokens: tokens(model, "research_output_tokens", 2_000, &what)?,
                script_output_tokens: tokens(model, "script_output_tokens", 4_000, &what)?,
            });
        }
        if models.is_empty() {
            return Err(invalid(format!(
                "{what}: at least one [[profile.model]] is needed"
            )));
        }
        profiles.push(Profile {
            name,
            base_url,
            key_name,
            read_on,
            models,
        });
    }
    Ok(CompatibleFile { profiles })
}

#[cfg(test)]
mod tests {
    use super::*;

    const RAW: &str = include_str!("../../../data/providers/openai-compatible.toml");

    fn with(change: impl Fn(&str) -> String) -> Result<CompatibleFile, DataError> {
        parse_compatible(&change(RAW))
    }

    fn refused(result: Result<CompatibleFile, DataError>, word: &str) {
        let error = result.expect_err("should be refused").to_string();
        assert!(error.contains(word), "{error}");
    }

    #[test]
    fn the_shipped_file_has_a_free_local_profile() {
        let file = parse_compatible(RAW).unwrap();
        let local = file.profile("local").unwrap();
        assert_eq!(local.base_url, "http://localhost:11434/v1/");
        assert_eq!(local.key_name, None);
        assert_eq!(local.models.len(), 1);
        // The name `llama-server --alias` gives the registered Qwen3-8B (F6).
        assert_eq!(local.models[0].model, "qwen3-8b");
        assert_eq!(local.models[0].price_in_per_million, Micros::ZERO);
        assert_eq!(local.models[0].price_out_per_million, Micros::ZERO);
        assert_eq!(file.names(), ["local"]);
        // The same data is built into the program.
        assert_eq!(crate::load().unwrap().compatible, file);
    }

    #[test]
    fn a_cloud_profile_needs_https_a_key_name_and_prices() {
        let cloud = r#"
[[profile]]
name = "example"
base_url = "https://api.example.com/v1/"
key_name = "example_api_key"
read_on = "2026-01-01"
[[profile.model]]
model = "m"
price_in_per_million = "0.50"
price_out_per_million = "1.50"
seconds = 30
requests_per_minute = 60
research_output_tokens = 9000
"#;
        let file = parse_compatible(cloud).unwrap();
        let profile = &file.profiles[0];
        assert_eq!(profile.key_name.as_deref(), Some("example_api_key"));
        assert_eq!(profile.models[0].price_out_per_million, Micros(1_500_000));
        assert_eq!(profile.models[0].research_output_tokens, 9000);
        assert_eq!(profile.models[0].script_output_tokens, 4000);
        // A cloud address without https is refused; a cloud service must have a key name.
        refused(
            parse_compatible(&cloud.replace("https://api", "http://api")),
            "https",
        );
        refused(
            parse_compatible(&cloud.replace("key_name = \"example_api_key\"\n", "")),
            "key_name",
        );
    }

    #[test]
    fn addresses_that_could_send_a_key_somewhere_unexpected_are_refused() {
        for bad in [
            "ftp://localhost/v1/",
            "http://example.com/v1/",
            "http://localhost.evil.com/v1/",
            "https://user:pass@api.example.com/v1/",
            "https://api.example.com/v1",
            "https:///v1/",
            "http://localhost:11434@evil.com/v1/",
        ] {
            assert!(check_base_url(bad).is_err(), "{bad}");
        }
        for good in [
            "https://api.example.com/v1/",
            "http://localhost:11434/v1/",
            "http://127.0.0.1:8080/",
            "http://[::1]:8080/v1/",
        ] {
            assert_eq!(check_base_url(good), Ok(()), "{good}");
        }
    }

    #[test]
    fn a_bad_file_is_refused_with_the_reason() {
        refused(with(|r| r.replace("\"local\"", "\"Local Server\"")), "name");
        refused(
            with(|r| {
                r.replace(
                    "price_in_per_million = \"0\"",
                    "price_in_per_million = \"-1\"",
                )
            }),
            "price_in_per_million",
        );
        refused(
            with(|r| r.replace("[[profile.model]]", "[[profile.nothing]]")),
            "model",
        );
        refused(
            with(|r| {
                format!(
                    "{r}\n[[profile]]\nname = \"local\"\nbase_url = \"http://localhost:1/\"\nread_on = \"x\"\n[[profile.model]]\nmodel = \"m\"\nprice_in_per_million = \"0\"\nprice_out_per_million = \"0\"\nseconds = 1\nrequests_per_minute = 0\n"
                )
            }),
            "twice",
        );
        refused(
            with(|r| {
                format!(
                    "{r}\n[[profile.model]]\nmodel = \"qwen3-8b\"\nprice_in_per_million = \"0\"\nprice_out_per_million = \"0\"\nseconds = 1\nrequests_per_minute = 0\n"
                )
            }),
            "twice",
        );
        refused(parse_compatible("name = 1"), "profile");
    }
}
