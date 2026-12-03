//! The sidecars this program knows and the limits it holds them to (`data/sidecars.toml`).

use crate::DataError;

const FILE: &str = "data/sidecars.toml";

fn invalid(reason: impl Into<String>) -> DataError {
    DataError::Invalid {
        file: FILE,
        reason: reason.into(),
    }
}

/// What a sidecar does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidecarKind {
    Speech,
    Transcribe,
}

impl SidecarKind {
    pub fn name(self) -> &'static str {
        match self {
            SidecarKind::Speech => "speech",
            SidecarKind::Transcribe => "transcribe",
        }
    }
}

/// One sidecar a person can choose by name.
#[derive(Clone, Debug, PartialEq)]
pub struct SidecarEntry {
    pub name: String,
    pub kind: SidecarKind,
    /// `@topslate`, a bare program name, or an absolute path.
    pub command: String,
    pub args: Vec<String>,
    /// For the time shown in an estimate.
    pub seconds_per_audio_minute: f64,
    /// What a person is told when it cannot be started.
    pub install: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SidecarFile {
    pub start_seconds: u32,
    pub request_floor_seconds: u32,
    pub slack: f64,
    pub max_answer_bytes: u32,
    pub memory_share: f64,
    pub sidecars: Vec<SidecarEntry>,
}

impl SidecarFile {
    pub fn entry(&self, name: &str) -> Option<&SidecarEntry> {
        self.sidecars.iter().find(|s| s.name == name)
    }

    /// The names of the sidecars of one kind, for a message.
    pub fn names(&self, kind: SidecarKind) -> Vec<&str> {
        self.sidecars
            .iter()
            .filter(|s| s.kind == kind)
            .map(|s| s.name.as_str())
            .collect()
    }
}

/// A name a person types: lower-case letters, digits and `-`.
fn plain(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 40
        && !name.starts_with('-')
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// `@topslate`, a bare program name, or an absolute path. Never a relative path with a folder in it:
/// what that names would depend on where the program was started.
fn command_ok(command: &str) -> bool {
    command == "@topslate"
        || command.starts_with('/')
        || (!command.is_empty()
            && !command.starts_with('-')
            && !command.starts_with('@')
            && !command.contains('/')
            && !command.contains('\\'))
}

pub fn parse_sidecars(text: &str) -> Result<SidecarFile, DataError> {
    let table: toml::Table = text
        .parse()
        .map_err(|e: toml::de::Error| invalid(format!("not valid TOML: {e} (sidecars)")))?;
    let whole = |key: &str, low: i64, high: i64| -> Result<u32, DataError> {
        table
            .get(key)
            .and_then(toml::Value::as_integer)
            .filter(|n| (low..=high).contains(n))
            .and_then(|n| u32::try_from(n).ok())
            .ok_or_else(|| {
                invalid(format!(
                    "`{key}` must be a whole number from {low} to {high}"
                ))
            })
    };
    let number = |key: &str, above: f64, upto: f64| -> Result<f64, DataError> {
        table
            .get(key)
            .and_then(|v| v.as_float().or_else(|| v.as_integer().map(|n| n as f64)))
            .filter(|n| *n > above && *n <= upto)
            .ok_or_else(|| {
                invalid(format!(
                    "`{key}` must be a number above {above} and at most {upto}"
                ))
            })
    };
    let mut sidecars: Vec<SidecarEntry> = Vec::new();
    let entries = table
        .get("sidecar")
        .and_then(toml::Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    for entry in entries {
        let entry = entry
            .as_table()
            .ok_or_else(|| invalid("each [[sidecar]] must be a table"))?;
        let text_of = |key: &str| entry.get(key).and_then(toml::Value::as_str).map(str::trim);
        let name = text_of("name")
            .filter(|n| plain(n))
            .ok_or_else(|| {
                invalid("each sidecar needs a `name` of lower-case letters, digits and `-`")
            })?
            .to_string();
        if name == "default" {
            return Err(invalid(
                "a sidecar cannot be called `default`: that word means \"no sidecar\"",
            ));
        }
        if sidecars.iter().any(|s| s.name == name) {
            return Err(invalid(format!("the sidecar `{name}` is listed twice")));
        }
        let kind = match text_of("kind") {
            Some("speech") => SidecarKind::Speech,
            Some("transcribe") => SidecarKind::Transcribe,
            _ => {
                return Err(invalid(format!(
                    "sidecar `{name}`: `kind` must be `speech` or `transcribe`"
                )));
            }
        };
        let command = text_of("command")
            .filter(|c| command_ok(c))
            .ok_or_else(|| {
                invalid(format!(
                    "sidecar `{name}`: `command` must be `@topslate`, a program name without a folder, or an absolute path"
                ))
            })?
            .to_string();
        let args = match entry.get("args") {
            None => Vec::new(),
            Some(value) => value
                .as_array()
                .and_then(|list| {
                    list.iter()
                        .map(|a| a.as_str().map(str::to_string))
                        .collect::<Option<Vec<String>>>()
                })
                .ok_or_else(|| {
                    invalid(format!("sidecar `{name}`: `args` must be a list of text"))
                })?,
        };
        let seconds_per_audio_minute = entry
            .get("seconds_per_audio_minute")
            .and_then(|v| v.as_float().or_else(|| v.as_integer().map(|n| n as f64)))
            .filter(|n| *n > 0.0 && *n <= 36_000.0)
            .ok_or_else(|| {
                invalid(format!(
                    "sidecar `{name}`: `seconds_per_audio_minute` must be above 0"
                ))
            })?;
        let install = text_of("install")
            .filter(|t| !t.is_empty())
            .ok_or_else(|| {
                invalid(format!(
                    "sidecar `{name}`: `install` must say what a person installs to use it"
                ))
            })?
            .to_string();
        sidecars.push(SidecarEntry {
            name,
            kind,
            command,
            args,
            seconds_per_audio_minute,
            install,
        });
    }
    Ok(SidecarFile {
        start_seconds: whole("start_seconds", 1, 3600)?,
        request_floor_seconds: whole("request_floor_seconds", 1, 3600)?,
        slack: number("slack", 0.999, 100.0)?,
        max_answer_bytes: whole("max_answer_bytes", 1000, 100_000_000)?,
        memory_share: number("memory_share", 0.0, 1.0)?,
        sidecars,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const RAW: &str = include_str!("../../../data/sidecars.toml");

    fn refused(text: &str, word: &str) {
        let error = parse_sidecars(text)
            .expect_err("should be refused")
            .to_string();
        assert!(error.contains(word), "{error}");
    }

    #[test]
    fn the_shipped_file_has_generous_limits_and_the_two_stand_ins() {
        let file = parse_sidecars(RAW).unwrap();
        // A new program can take seconds to start on a Mac, and a model takes longer to load.
        assert!(file.start_seconds >= 60);
        assert_eq!(file.request_floor_seconds, 60);
        assert_eq!(file.slack, 3.0);
        assert_eq!(file.max_answer_bytes, 4_000_000);
        assert_eq!(file.memory_share, 0.6);
        let voice = file.entry("stand-in-voice").unwrap();
        assert_eq!(voice.kind, SidecarKind::Speech);
        assert_eq!(voice.command, "@topslate");
        assert_eq!(voice.args, ["sidecar", "stand-in", "speech"]);
        assert_eq!(
            file.names(SidecarKind::Speech),
            ["stand-in-voice", "parler-indic"]
        );
        let parler = file.entry("parler-indic").unwrap();
        assert_eq!(&parler.args[..2], ["sidecar", "parler"]);
        assert!(
            parler.args.contains(&"hi=Divya".to_string())
                && parler.args.contains(&"mr=Sunita".to_string())
        );
        assert_eq!(
            file.names(SidecarKind::Transcribe),
            ["stand-in-recogniser", "whisper-small"]
        );
        let whisper = file.entry("whisper-small").unwrap();
        assert_eq!(whisper.command, "@topslate");
        assert_eq!(
            whisper.args,
            ["sidecar", "whisper", "--model", "ggml-small.bin"]
        );
        assert!(
            whisper.install.contains("brew install whisper-cpp"),
            "{}",
            whisper.install
        );
        assert!(file.entry("nothing").is_none());
        assert_eq!(crate::load().unwrap().sidecars, file);
    }

    #[test]
    fn limits_out_of_range_are_refused() {
        refused(
            &RAW.replace("start_seconds = 120", "start_seconds = 0"),
            "start_seconds",
        );
        refused(
            &RAW.replace("start_seconds = 120", "start_seconds = 100000"),
            "start_seconds",
        );
        refused(
            &RAW.replace("request_floor_seconds = 60", "request_floor_seconds = -1"),
            "request_floor_seconds",
        );
        refused(&RAW.replace("slack = 3.0", "slack = 0.5"), "slack");
        refused(&RAW.replace("slack = 3.0\n", ""), "slack");
        refused(
            &RAW.replace("max_answer_bytes = 4000000", "max_answer_bytes = 10"),
            "max_answer_bytes",
        );
        refused(
            &RAW.replace("memory_share = 0.6", "memory_share = 1.5"),
            "memory_share",
        );
        refused(
            &RAW.replace("memory_share = 0.6", "memory_share = 0"),
            "memory_share",
        );
        refused("not toml [", "sidecars");
    }

    #[test]
    fn an_entry_that_is_not_whole_is_refused() {
        refused(
            &RAW.replace("kind = \"speech\"", "kind = \"singing\""),
            "kind",
        );
        refused(
            &RAW.replace("name = \"stand-in-voice\"", "name = \"stand in voice\""),
            "name",
        );
        // The same name twice, and the word that means "none".
        refused(
            &RAW.replace(
                "name = \"stand-in-recogniser\"",
                "name = \"stand-in-voice\"",
            ),
            "twice",
        );
        refused(
            &RAW.replace("name = \"stand-in-voice\"", "name = \"default\""),
            "default",
        );
        refused(
            &RAW.replacen("command = \"@topslate\"", "command = \"\"", 1),
            "command",
        );
        // A relative path with a folder in it is neither a bare name nor absolute.
        refused(
            &RAW.replacen("command = \"@topslate\"", "command = \"../bin/voice\"", 1),
            "command",
        );
        refused(
            &RAW.replacen(
                "seconds_per_audio_minute = 1.0",
                "seconds_per_audio_minute = 0",
                1,
            ),
            "seconds_per_audio_minute",
        );
        refused(
            &RAW.replacen(
                "install = \"It is part of this program; nothing needs installing.\"",
                "install = \"\"",
                1,
            ),
            "install",
        );
        refused(
            &RAW.replacen(
                "args = [\"sidecar\", \"stand-in\", \"speech\"]",
                "args = [1]",
                1,
            ),
            "args",
        );
        // A file with no sidecars at all is fine: the limits still load.
        let none = &RAW[..RAW.find("[[sidecar]]").unwrap()];
        assert!(parse_sidecars(none).unwrap().sidecars.is_empty());
    }
}
