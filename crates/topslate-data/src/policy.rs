//! The words and numbers of the autonomy levels (`data/policy.toml`).

use crate::DataError;

const FILE: &str = "data/policy.toml";

fn invalid(reason: impl Into<String>) -> DataError {
    DataError::Invalid {
        file: FILE,
        reason: reason.into(),
    }
}

/// One step of autonomy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LevelInfo {
    /// 0 to 3.
    pub number: u8,
    /// One lower-case word.
    pub name: String,
    /// What may be done at this level, in a sentence.
    pub meaning: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PolicyFile {
    /// Exactly four, numbered 0 to 3, in order.
    pub levels: Vec<LevelInfo>,
    /// The most items one day may publish. 0 switches publishing off.
    pub max_publishes_per_day: u32,
}

impl PolicyFile {
    pub fn level(&self, number: u8) -> Option<&LevelInfo> {
        self.levels.iter().find(|l| l.number == number)
    }

    /// "0 advise, 1 draft, ..." for help texts.
    pub fn list(&self) -> String {
        self.levels
            .iter()
            .map(|l| format!("{} {}", l.number, l.name))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

pub fn parse_policy(text: &str) -> Result<PolicyFile, DataError> {
    let table: toml::Table = text
        .parse()
        .map_err(|e: toml::de::Error| invalid(format!("not valid TOML: {e} (policy file)")))?;
    let limit = table
        .get("max_publishes_per_day")
        .and_then(toml::Value::as_integer)
        .and_then(|n| u32::try_from(n).ok())
        .filter(|n| *n <= 100)
        .ok_or_else(|| invalid("`max_publishes_per_day` must be a whole number from 0 to 100"))?;
    let entries = table
        .get("level")
        .and_then(toml::Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    if entries.len() != 4 {
        return Err(invalid(format!(
            "four [[level]] entries are needed (0 to 3), found {}",
            entries.len()
        )));
    }
    let mut levels = Vec::new();
    for (expected, entry) in entries.iter().enumerate() {
        let entry = entry
            .as_table()
            .ok_or_else(|| invalid("each [[level]] must be a table"))?;
        let number = entry
            .get("number")
            .and_then(toml::Value::as_integer)
            .ok_or_else(|| invalid("each level needs a whole `number`"))?;
        if number != expected as i64 {
            return Err(invalid(format!(
                "the levels must be numbered 0, 1, 2, 3 once each and in order; entry {} is numbered {number}",
                expected + 1
            )));
        }
        let text_of = |key: &str| {
            entry
                .get(key)
                .and_then(toml::Value::as_str)
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .map(str::to_string)
                .ok_or_else(|| invalid(format!("level {number}: `{key}` must be non-empty text")))
        };
        let name = text_of("name")?;
        if !name.chars().all(|c| c.is_ascii_lowercase()) {
            return Err(invalid(format!(
                "level {number}: the name `{name}` must be one lower-case word"
            )));
        }
        levels.push(LevelInfo {
            number: expected as u8,
            name,
            meaning: text_of("meaning")?,
        });
    }
    Ok(PolicyFile {
        levels,
        max_publishes_per_day: limit,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const RAW: &str = include_str!("../../../data/policy.toml");

    fn refused(text: &str, word: &str) {
        let error = parse_policy(text)
            .expect_err("should be refused")
            .to_string();
        assert!(error.contains(word), "{error}");
    }

    #[test]
    fn the_shipped_file_has_four_levels_in_order_and_a_daily_limit_of_one() {
        let file = parse_policy(RAW).unwrap();
        let named: Vec<(u8, &str)> = file
            .levels
            .iter()
            .map(|l| (l.number, l.name.as_str()))
            .collect();
        assert_eq!(
            named,
            [(0, "advise"), (1, "draft"), (2, "make"), (3, "publish")]
        );
        assert_eq!(file.max_publishes_per_day, 1);
        assert_eq!(file.level(2).unwrap().name, "make");
        assert!(file.level(4).is_none());
        assert_eq!(file.list(), "0 advise, 1 draft, 2 make, 3 publish");
        // The same data is built into the program.
        assert_eq!(crate::load().unwrap().policy, file);
    }

    #[test]
    fn a_file_that_does_not_describe_all_four_levels_once_is_refused() {
        // A level missing, repeated, out of order, or numbered beyond 3.
        refused(&RAW.replace("number = 3", "number = 2"), "level");
        let mut parts: Vec<&str> = RAW.split("[[level]]").collect();
        parts.swap(1, 2);
        refused(&parts.join("[[level]]"), "order");
        refused(&RAW.replace("number = 3", "number = 4"), "level");
        let without_last = &RAW[..RAW.rfind("[[level]]").unwrap()];
        refused(without_last, "four");
    }

    #[test]
    fn names_meanings_and_the_limit_are_checked() {
        refused(
            &RAW.replace("name = \"draft\"", "name = \"Draft Mode\""),
            "name",
        );
        refused(&RAW.replace("name = \"draft\"", "name = \"\""), "name");
        refused(
            &RAW.replace(
                "meaning = \"Read, explain and propose. Changes nothing.\"",
                "meaning = \"\"",
            ),
            "meaning",
        );
        refused(
            &RAW.replace("max_publishes_per_day = 1", "max_publishes_per_day = -1"),
            "max_publishes_per_day",
        );
        refused(
            &RAW.replace("max_publishes_per_day = 1", "max_publishes_per_day = 1000"),
            "max_publishes_per_day",
        );
        refused(
            &RAW.replace("max_publishes_per_day = 1\n", ""),
            "max_publishes_per_day",
        );
        assert_eq!(
            parse_policy(&RAW.replace("max_publishes_per_day = 1", "max_publishes_per_day = 0"))
                .unwrap()
                .max_publishes_per_day,
            0
        );
        refused("not toml [", "policy");
    }
}
