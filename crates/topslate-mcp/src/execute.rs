//! Running one tool call from start to finish, without the protocol.

use serde_json::{Map, Value, json};

use crate::call::{CallError, Tool, ToolArgs, check_policy};
use crate::runner::{Outcome, Runner};
use crate::spec;

/// What a tool call did, once it was allowed to run.
#[derive(Debug, Clone, PartialEq)]
pub enum Executed {
    /// It finished; its JSON.
    Done(Value),
    /// It would spend money that nobody approved, and did nothing. Carries the price.
    NeedsApproval {
        estimate: Option<i64>,
        message: String,
    },
    /// It ran and did not finish: the command's own `{error: {code, message}}`.
    Failed { error: Value },
}

/// Runs a tool call from start to finish: the arguments are checked, the folder guard and the
/// policy are asked, and then the real command (or the spec file) is run. A refusal is an `Err`
/// and nothing ran. The protocol server and the agent loop both call this, so neither can do
/// anything the other could not.
pub fn execute(runner: &Runner, tool: Tool, args: &ToolArgs) -> Result<Executed, CallError> {
    match tool {
        Tool::SpecRead | Tool::SpecWrite => run_spec(runner, tool, args),
        _ => Ok(match runner.call(tool, args)? {
            Outcome::Done(value) => Executed::Done(value),
            Outcome::NeedsApproval {
                estimate, message, ..
            } => Executed::NeedsApproval { estimate, message },
            Outcome::Failed { error } => Executed::Failed { error },
        }),
    }
}

fn run_spec(runner: &Runner, tool: Tool, args: &ToolArgs) -> Result<Executed, CallError> {
    let given = args
        .project
        .as_deref()
        .ok_or_else(|| CallError::Refused(format!("`{}` needs a `project`", tool.name())))?;
    for name in args.given() {
        if !tool.allowed().contains(&name) {
            return Err(CallError::Refused(format!(
                "`{name}` is not an argument of `{}`",
                tool.name()
            )));
        }
    }
    let project = runner.roots().project(given)?;
    check_policy(tool, args, runner.level(), runner.max_approve())?;
    if tool == Tool::SpecRead {
        let text = spec::read(runner.roots(), &project)?;
        return Ok(Executed::Done(json!({"spec": text})));
    }
    let content = args
        .content
        .as_deref()
        .ok_or_else(|| CallError::Refused("`spec_write` needs `content`".into()))?;
    spec::write(runner.roots(), &project, content)?;
    Ok(Executed::Done(
        json!({"written": true, "bytes": content.len()}),
    ))
}

/// A tool as a model is told about it.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    /// A JSON Schema object for the arguments.
    pub schema: Value,
}

/// One tool as a model is told about it: the words, the effects, and the arguments it takes.
pub fn tool_spec(tool: Tool) -> ToolSpec {
    let mut properties = Map::new();
    for name in tool.allowed() {
        properties.insert((*name).to_string(), property(name));
    }
    let required: Vec<&str> = match tool {
        Tool::Commands => Vec::new(),
        Tool::SpecWrite => vec!["project", "content"],
        Tool::Edit => vec!["project", "action"],
        _ => vec!["project"],
    };
    // What the tool does is stated from the same declaration the policy uses, so the words an agent
    // reads and the rule that is applied cannot differ.
    let effects = topslate_policy::describe_effects(&tool.effects(&ToolArgs::default()));
    ToolSpec {
        name: tool.name().to_string(),
        description: format!("{} Effects: {effects}", description(tool)),
        schema: json!({
            "type": "object",
            "properties": Value::Object(properties),
            "required": required,
            "additionalProperties": false,
        }),
    }
}

/// All ten tools.
pub fn tool_specs() -> Vec<ToolSpec> {
    Tool::ALL.into_iter().map(tool_spec).collect()
}

/// What each argument is, for the tool's input schema.
fn property(name: &str) -> Value {
    match name {
        "project" => {
            json!({"type": "string", "description": "The project folder: a path relative to the first folder this server may use, or an absolute path inside one."})
        }
        "content" => {
            json!({"type": "string", "description": "The whole spec file, as text. It must be a valid spec (at most 1 MB) or nothing is written."})
        }
        "approve_dollars" => {
            json!({"type": "number", "exclusiveMinimum": 0, "description": "Permission to spend up to this many dollars. Only the person may give it: ask them, using the price a call without it returns. At most the server's ceiling."})
        }
        "stand_in" => {
            json!({"type": "string", "enum": ["free", "priced"], "description": "Use free stand-in providers instead of the real one: `free` shows no prices, `priced` shows real prices. Nothing is called and nothing is spent."})
        }
        "voice" => {
            json!({"type": "string", "description": "The narrator's voice, such as Kore. Remembered by the project."})
        }
        "language" => {
            json!({"type": "string", "description": "Language code for speech and word timings, such as en, hi or mr. Remembered by the project."})
        }
        "image_size" => {
            json!({"type": "string", "enum": ["1k", "2k", "4k"], "description": "Picture size. Remembered by the project."})
        }
        "music" => {
            json!({"type": "boolean", "description": "false makes no music track; true makes one again after an earlier false."})
        }
        "transcribe" => {
            json!({"type": "boolean", "description": "false estimates word timings from the script; true asks a transcriber again."})
        }
        "voice_check" => {
            json!({"type": "string", "enum": ["warn", "block"], "description": "warn reports a voice that does not say the script; block fails the scene."})
        }
        "voice_provider" => {
            json!({"type": "string", "description": "Make the voices with a sidecar (a local model on this computer) instead of the provider's voice: free. A name from `data/sidecars.toml`, such as stand-in-voice; `default` goes back. Remembered by the project."})
        }
        "recogniser" => {
            json!({"type": "string", "description": "Hear the word timings with a sidecar instead of the provider's transcriber: free. A name from `data/sidecars.toml`, such as stand-in-recogniser; `default` goes back. Remembered by the project."})
        }
        "presets" => {
            json!({"type": "array", "items": {"type": "string"}, "maxItems": 8, "description": "Export sizes to write, such as landscape-1080 or draft-360. Default: landscape-1080 and vertical-1080."})
        }
        "action" => {
            json!({"type": "string", "enum": crate::call::EDIT_ACTIONS, "description": "The edit: split (cut the scene playing at `at` in two), trim (move a scene's end by `by`, or its start with `head`), roll (move the cut after `scene` by `by`; the video keeps its length), slip (show a part of the video `by` later in a footage scene, keeping its length), move (put `scene` at position `to`)."})
        }
        "scene" => {
            json!({"type": "string", "description": "The scene's id, as `status` and the script file show it. For trim, roll, slip and move."})
        }
        "at" => {
            json!({"type": "string", "description": "For split: where to cut, from the start of the video. Seconds (`9.5`) or frames (`228f`)."})
        }
        "by" => {
            json!({"type": "string", "description": "For trim, roll and slip: how far. Seconds (`2.5`) or frames (`48f`); a minus sign means earlier or shorter."})
        }
        "head" => {
            json!({"type": "boolean", "description": "For trim: true moves the start of the scene (`by` is cut off its head); a clip's in point moves with it."})
        }
        "to" => {
            json!({"type": "integer", "minimum": 1, "description": "For move: the new position in the scene order, counting from 1."})
        }
        other => json!({"description": other}),
    }
}

fn description(tool: Tool) -> &'static str {
    match tool {
        Tool::Status => {
            "Show a project: scenes, problems, spending so far and finished videos. Spends nothing."
        }
        Tool::Estimate => {
            "Show what the remaining paid work would cost. Spends nothing and changes nothing but the options the project remembers."
        }
        Tool::Generate => {
            "Make the pictures, voices, word timings and music. THIS SPENDS THE PERSON'S MONEY. Without `approve_dollars` it does nothing and answers with the price (status needs_approval); call it that way first and ask the person. With `approve_dollars` it may spend up to that amount, never more than the server's ceiling and the project's and day's limits, which no tool can change."
        }
        Tool::Render => {
            "Write the finished videos from what is already made. Spends nothing. Refuses a project that still lacks pictures or voices."
        }
        Tool::SpecRead => "Read the project's script file (video.spec.md) as text.",
        Tool::SpecWrite => {
            "Replace the project's script file with `content`. The text is checked as a spec first and the file is replaced whole, or not at all. Changing the script can make `generate` owe new paid work: estimate afterwards."
        }
        Tool::Commands => "List every command of the program and its options, as JSON.",
        Tool::Edit => {
            "Cut and trim scenes: split, trim, roll, slip or move. One edit per call; each is kept in the project's history and can be taken back with `undo`. It cannot delete a scene. A clip of footage can never be moved outside its video. The answer lists the scenes as they now are. Spends nothing."
        }
        Tool::Undo => {
            "Take back the last edit to the project (one made by `edit`, by `spec_write`, or by hand in the script file). Answers `nothing to undo` when there is none. Spends nothing."
        }
        Tool::Redo => "Make again the edit that `undo` last took back. Spends nothing.",
    }
}
