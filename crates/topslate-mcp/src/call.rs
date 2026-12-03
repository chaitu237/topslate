//! The tools, and the checks on every argument.
//!
//! A tool call becomes the exact command line of a real `topslate` command. Nothing an agent sends is
//! passed through as it came: every value is checked against a short list of what is allowed, and
//! values are written as `--option=value` so that one can never be read as another option.

use serde::Deserialize;
use topslate_core::Micros;
use topslate_policy::{
    Action, Actor, Context, Decision, Effects, Level, Publishing, Room, Spend, decide,
};

use crate::guard::{GuardError, Project, Roots};

/// The ten things an agent may do. There is no tool that deletes, changes a limit, makes a
/// project, researches (it spends) or touches the API key. `edit` cuts and trims scenes but
/// cannot delete one; `undo` and `redo` walk the project's own history (the owner's choice,
/// 2026-11-16).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Tool {
    Status,
    Estimate,
    Generate,
    Render,
    SpecRead,
    SpecWrite,
    Commands,
    Edit,
    Undo,
    Redo,
}

/// What `edit` may do. The command line also has `delete`; an agent does not.
pub const EDIT_ACTIONS: [&str; 5] = ["split", "trim", "roll", "slip", "move"];

impl Tool {
    pub const ALL: [Tool; 10] = [
        Tool::Status,
        Tool::Estimate,
        Tool::Generate,
        Tool::Render,
        Tool::SpecRead,
        Tool::SpecWrite,
        Tool::Commands,
        Tool::Edit,
        Tool::Undo,
        Tool::Redo,
    ];

    pub fn from_name(name: &str) -> Option<Tool> {
        Tool::ALL.into_iter().find(|t| t.name() == name)
    }

    pub fn name(self) -> &'static str {
        match self {
            Tool::Status => "status",
            Tool::Estimate => "estimate",
            Tool::Generate => "generate",
            Tool::Render => "render",
            Tool::SpecRead => "spec_read",
            Tool::SpecWrite => "spec_write",
            Tool::Commands => "commands",
            Tool::Edit => "edit",
            Tool::Undo => "undo",
            Tool::Redo => "redo",
        }
    }

    /// Whether the tool runs a `topslate` command (the spec tools read and write one file instead).
    pub fn runs_command(self) -> bool {
        !matches!(self, Tool::SpecRead | Tool::SpecWrite)
    }

    /// The arguments the tool has. Any other is refused, not ignored.
    pub fn allowed(self) -> &'static [&'static str] {
        const MAKE: [&str; 10] = [
            "project",
            "stand_in",
            "voice",
            "language",
            "image_size",
            "music",
            "transcribe",
            "voice_check",
            "voice_provider",
            "recogniser",
        ];
        match self {
            Tool::Status | Tool::SpecRead | Tool::Undo | Tool::Redo => &["project"],
            Tool::Edit => &["project", "action", "scene", "at", "by", "head", "to"],
            Tool::Estimate => &MAKE,
            Tool::Generate => &[
                "project",
                "stand_in",
                "voice",
                "language",
                "image_size",
                "music",
                "transcribe",
                "voice_check",
                "voice_provider",
                "recogniser",
                "approve_dollars",
            ],
            Tool::Render => &["project", "presets"],
            Tool::SpecWrite => &["project", "content"],
            Tool::Commands => &[],
        }
    }
}

/// Everything any tool can be given. A field that is not here (a spending limit, a key, a flag) is
/// refused when the JSON is read.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolArgs {
    pub project: Option<String>,
    pub content: Option<String>,
    pub approve_dollars: Option<f64>,
    pub stand_in: Option<String>,
    pub voice: Option<String>,
    pub language: Option<String>,
    pub image_size: Option<String>,
    pub music: Option<bool>,
    pub transcribe: Option<bool>,
    pub voice_check: Option<String>,
    pub voice_provider: Option<String>,
    pub recogniser: Option<String>,
    pub presets: Option<Vec<String>>,
    /// `edit`: which edit.
    pub action: Option<String>,
    /// `edit`: the scene's id.
    pub scene: Option<String>,
    /// `edit split`: where to cut.
    pub at: Option<String>,
    /// `edit trim`, `roll`, `slip`: how far.
    pub by: Option<String>,
    /// `edit trim`: move the start, not the end.
    pub head: Option<bool>,
    /// `edit move`: the new position, from 1.
    pub to: Option<u32>,
}

impl ToolArgs {
    /// Reads tool arguments from JSON, refusing any field no tool has.
    pub fn deserialize_checked(value: serde_json::Value) -> Result<ToolArgs, CallError> {
        serde_json::from_value(value).map_err(|e| CallError::Refused(e.to_string()))
    }

    /// The names of the arguments that were given.
    pub fn given(&self) -> Vec<&'static str> {
        let mut names = Vec::new();
        let mut note = |name: &'static str, present: bool| {
            if present {
                names.push(name);
            }
        };
        note("project", self.project.is_some());
        note("content", self.content.is_some());
        note("approve_dollars", self.approve_dollars.is_some());
        note("stand_in", self.stand_in.is_some());
        note("voice", self.voice.is_some());
        note("language", self.language.is_some());
        note("image_size", self.image_size.is_some());
        note("music", self.music.is_some());
        note("transcribe", self.transcribe.is_some());
        note("voice_check", self.voice_check.is_some());
        note("voice_provider", self.voice_provider.is_some());
        note("recogniser", self.recogniser.is_some());
        note("presets", self.presets.is_some());
        note("action", self.action.is_some());
        note("scene", self.scene.is_some());
        note("at", self.at.is_some());
        note("by", self.by.is_some());
        note("head", self.head.is_some());
        note("to", self.to.is_some());
        names
    }
}

#[derive(Debug, thiserror::Error)]
pub enum CallError {
    /// An argument that is not allowed. The message is for the agent and says what is.
    #[error("{0}")]
    Refused(String),
    #[error(transparent)]
    Guard(#[from] GuardError),
    /// The policy refused the call. `rule` is the policy's name for the reason, for a log.
    #[error("{message}")]
    Policy { rule: &'static str, message: String },
}

fn refuse<T>(text: impl Into<String>) -> Result<T, CallError> {
    Err(CallError::Refused(text.into()))
}

/// A command to run: its arguments, and the project it was checked for (checked again just before
/// it is started).
#[derive(Debug)]
pub struct CommandLine {
    pub argv: Vec<String>,
    pub project: Option<Project>,
}

/// A name that cannot start with a dash or hold a space: letters, digits, `-` and `_`, then a limit.
fn plain(what: &str, value: &str, longest: usize) -> Result<(), CallError> {
    let fine = !value.is_empty()
        && value.len() <= longest
        && !value.starts_with('-')
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if fine {
        Ok(())
    } else {
        refuse(format!(
            "`{what}` must be 1 to {longest} letters, digits, `-` or `_`, and not start with `-`"
        ))
    }
}

fn one_of(what: &str, value: &str, allowed: &[&str]) -> Result<(), CallError> {
    if allowed.contains(&value) {
        Ok(())
    } else {
        refuse(format!("`{what}` must be one of: {}", allowed.join(", ")))
    }
}

/// A length or a position as `topslate edit` reads it: seconds (`2.5`, `2.5s`) or whole frames
/// (`48f`), with an optional minus sign. Nothing else, so it can never be read as an option.
fn time(what: &str, value: &str) -> Result<(), CallError> {
    let body = value.strip_prefix('-').unwrap_or(value);
    let digits = |text: &str| {
        !text.is_empty() && text.len() <= 9 && text.bytes().all(|b| b.is_ascii_digit())
    };
    let fine = match body.strip_suffix('f') {
        Some(frames) => digits(frames),
        None => {
            let seconds = body.strip_suffix('s').unwrap_or(body);
            match seconds.split_once('.') {
                Some((whole, part)) => digits(whole) && digits(part),
                None => digits(seconds),
            }
        }
    };
    if fine {
        Ok(())
    } else {
        refuse(format!(
            "`{what}` must be seconds (`2.5` or `2.5s`) or frames (`48f`), with an optional minus sign"
        ))
    }
}

/// The arguments of one `edit` call, checked: each action needs its own values and takes no others.
fn edit_arguments(args: &ToolArgs) -> Result<Vec<String>, CallError> {
    let Some(action) = args.action.as_deref() else {
        return refuse(format!(
            "`edit` needs an `action`: one of {}",
            EDIT_ACTIONS.join(", ")
        ));
    };
    one_of("action", action, &EDIT_ACTIONS)?;
    let takes: &[&str] = match action {
        "split" => &["at"],
        "trim" => &["scene", "by", "head"],
        "move" => &["scene", "to"],
        _ => &["scene", "by"],
    };
    for (name, given) in [
        ("scene", args.scene.is_some()),
        ("at", args.at.is_some()),
        ("by", args.by.is_some()),
        ("head", args.head.is_some()),
        ("to", args.to.is_some()),
    ] {
        if given && !takes.contains(&name) {
            return refuse(format!("`{name}` is not an argument of `edit {action}`"));
        }
        if !given && takes.contains(&name) && name != "head" {
            return refuse(format!("`edit {action}` needs `{name}`"));
        }
    }
    let mut argv = vec![action.to_string()];
    if let Some(scene) = &args.scene {
        plain("scene", scene, 64)?;
        argv.push(scene.clone());
    }
    if let Some(at) = &args.at {
        time("at", at)?;
        argv.push(format!("--at={at}"));
    }
    if let Some(by) = &args.by {
        time("by", by)?;
        argv.push(format!("--by={by}"));
    }
    if args.head == Some(true) {
        argv.push("--head".into());
    }
    if let Some(to) = args.to {
        if !(1..=10_000).contains(&to) {
            return refuse("`to` is a position in the scene order, counting from 1");
        }
        argv.push(format!("--to={to}"));
    }
    Ok(argv)
}

/// Dollars as the command reads them: at least two decimals, up to six.
fn dollars(amount: Micros) -> String {
    let (whole, part) = (amount.0 / 1_000_000, amount.0 % 1_000_000);
    let mut fraction = format!("{part:06}");
    while fraction.len() > 2 && fraction.ends_with('0') {
        fraction.pop();
    }
    format!("{whole}.{fraction}")
}

/// The amount of an approval, when it is a usable amount: finite, above zero, and a whole number
/// of millionths of a dollar once rounded to six places.
fn approval_amount(amount: f64) -> Option<Micros> {
    if !amount.is_finite() || amount <= 0.0 {
        return None;
    }
    Micros::from_dollars(&format!("{amount:.6}")).filter(|m| m.0 > 0)
}

impl Tool {
    /// What the tool does. Never guessed from words. An estimate only reads, unless it is given an
    /// option that the project would remember (that is a write).
    pub fn effects(self, args: &ToolArgs) -> Effects {
        // A tool that runs a command does what the command declares (`topslate-policy`'s table); the
        // two spec tools have no command and are declared here.
        if self.runs_command() {
            // Every `edit` action is declared the same way; the one given is looked up, and
            // a call without a usable one is refused before it could run.
            let command = match (self, args.action.as_deref()) {
                (Tool::Edit, Some(action)) if EDIT_ACTIONS.contains(&action) => {
                    format!("edit {action}")
                }
                (Tool::Edit, _) => "edit split".to_string(),
                _ => self.name().to_string(),
            };
            let mut effects = topslate_policy::declared(&command).unwrap_or_else(|| {
                // Cannot happen (a test fails when a tool's command has no entry), but if it did,
                // the strictest answer: it may spend, so it needs level 2 and an approval.
                Effects::spends(Spend::Unknown)
            });
            if self == Tool::Estimate && args.remembers_options() {
                effects.writes = true;
            }
            return effects;
        }
        match self {
            Tool::SpecRead => Effects::reads(),
            _ => Effects::writes(),
        }
    }
}

impl ToolArgs {
    /// Whether an option is given that the project would remember.
    pub fn remembers_options(&self) -> bool {
        self.voice.is_some()
            || self.language.is_some()
            || self.image_size.is_some()
            || self.music.is_some()
            || self.transcribe.is_some()
            || self.voice_check.is_some()
            || self.voice_provider.is_some()
            || self.recogniser.is_some()
    }
}

/// Asks the policy whether this call may go ahead at this level. The folder guard has already
/// answered for the places (a project outside the folders never gets this far), and the spending
/// limits are the command's own, so the room is not known here and is not limited: the price is
/// checked by the command, which is the second gate. An approval is judged against the ceiling.
///
/// An `Ask` (a spend nobody has approved) is not a refusal: the command is run without an approval,
/// and it answers with the price for the agent to put to the person.
pub fn check_policy(
    tool: Tool,
    args: &ToolArgs,
    level: Level,
    max_approve: Micros,
) -> Result<(), CallError> {
    let approval = match args.approve_dollars {
        None => None,
        Some(amount) => Some(approval_amount(amount).ok_or_else(|| {
            CallError::Refused(format!(
                "`approve_dollars` must be above 0 and at most {max_approve} on this server"
            ))
        })?),
    };
    let everything = Micros(i64::MAX);
    let context = Context {
        level,
        room: Room {
            project: everything,
            day: everything,
        },
        approval,
        max_approve,
        auto_spend: Micros::ZERO,
        publishing: Publishing {
            standing: Vec::new(),
            max_per_day: 0,
            published_today: 0,
        },
    };
    let action = Action {
        name: tool.name().to_string(),
        actor: Actor::Agent,
        effects: Some(tool.effects(args)),
    };
    match decide(&context, &action) {
        Decision::Allow | Decision::Ask { .. } => Ok(()),
        Decision::Refuse { reason, rule } if rule == "approval-above-ceiling" => {
            Err(CallError::Policy {
                rule,
                message: format!(
                    "`approve_dollars` must be above 0 and at most {max_approve} on this server ({reason}; rule: {rule})"
                ),
            })
        }
        Decision::Refuse { reason, rule } => Err(CallError::Policy {
            rule,
            message: format!("{reason} (rule: {rule})"),
        }),
    }
}

/// As `command_line`, with the autonomy level of the server.
pub fn command_line_at(
    tool: Tool,
    args: &ToolArgs,
    roots: &Roots,
    max_approve: Micros,
    level: Level,
) -> Result<CommandLine, CallError> {
    if !tool.runs_command() {
        return refuse(format!("`{}` does not run a command", tool.name()));
    }
    for name in args.given() {
        if !tool.allowed().contains(&name) {
            return refuse(format!("`{name}` is not an argument of `{}`", tool.name()));
        }
    }
    check_policy(tool, args, level, max_approve)?;
    if tool == Tool::Commands {
        return Ok(CommandLine {
            argv: vec!["commands".into(), "--json".into()],
            project: None,
        });
    }
    let Some(given) = args.project.as_deref() else {
        return refuse(format!("`{}` needs a `project`", tool.name()));
    };
    let project = roots.project(given)?;
    let mut argv = vec![
        tool.name().to_string(),
        project.path().to_string_lossy().into_owned(),
    ];
    if tool == Tool::Edit {
        argv.extend(edit_arguments(args)?);
    }
    if let Some(value) = &args.stand_in {
        one_of("stand_in", value, &["free", "priced"])?;
        argv.push(format!("--stand-in={value}"));
    }
    if let Some(value) = &args.voice {
        plain("voice", value, 32)?;
        argv.push(format!("--voice={value}"));
    }
    if let Some(value) = &args.language {
        plain("language", value, 16)?;
        argv.push(format!("--language={value}"));
    }
    if let Some(value) = &args.image_size {
        one_of("image_size", value, &["1k", "2k", "4k"])?;
        argv.push(format!("--image-size={value}"));
    }
    match args.music {
        Some(true) => argv.push("--music".into()),
        Some(false) => argv.push("--no-music".into()),
        None => {}
    }
    match args.transcribe {
        Some(true) => argv.push("--transcribe".into()),
        Some(false) => argv.push("--no-transcribe".into()),
        None => {}
    }
    if let Some(value) = &args.voice_check {
        one_of("voice_check", value, &["warn", "block"])?;
        argv.push(format!("--voice-check={value}"));
    }
    if let Some(value) = &args.voice_provider {
        plain("voice_provider", value, 40)?;
        argv.push(format!("--voice-provider={value}"));
    }
    if let Some(value) = &args.recogniser {
        plain("recogniser", value, 40)?;
        argv.push(format!("--recogniser={value}"));
    }
    if let Some(amount) = args.approve_dollars {
        // `check_policy` already accepted the amount, and the ceiling with it.
        let Some(micros) = approval_amount(amount) else {
            return refuse("`approve_dollars` must be above 0");
        };
        argv.push(format!("--approve={}", dollars(micros)));
    }
    if let Some(presets) = &args.presets {
        if presets.len() > 8 {
            return refuse("`presets` may name at most 8");
        }
        for preset in presets {
            plain("presets", preset, 40)?;
            argv.push(format!("--preset={preset}"));
        }
    }
    argv.push("--json".into());
    Ok(CommandLine {
        argv,
        project: Some(project),
    })
}

/// The command a tool call becomes, after every check, at the usual level (`Make`). `max_approve`
/// is the most one call may approve. The project, when there is one, is resolved and checked by
/// `roots`, and the command is given the resolved path.
pub fn command_line(
    tool: Tool,
    args: &ToolArgs,
    roots: &Roots,
    max_approve: Micros,
) -> Result<CommandLine, CallError> {
    command_line_at(tool, args, roots, max_approve, Level::Make)
}
