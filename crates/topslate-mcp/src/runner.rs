//! Running the real command a tool stands for.
//!
//! Every tool that runs a command runs this same program (`topslate`) with `--json`, so the spending
//! rules, the limits, the remembered options and the Keychain are the command's own and nothing is
//! copied here. Commands run one at a time. A command that spends money is run only with the
//! approval the checks in `call` let through.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Mutex, PoisonError};

use serde_json::{Value, json};
use topslate_core::Micros;

use topslate_policy::Level;

use crate::call::{CallError, CommandLine, Tool, ToolArgs, command_line_at};
use crate::guard::Roots;

/// How much of what a command wrote on its error output is kept when it fails.
const STDERR_KEPT: usize = 2000;

/// What a command did.
#[derive(Debug)]
pub enum Outcome {
    /// It finished; its own JSON.
    Done(Value),
    /// It would spend money that has not been approved, and did nothing. An ordinary answer, not an
    /// error: it carries the price for the agent to put to the person.
    NeedsApproval {
        estimate: Option<i64>,
        message: String,
        error: Value,
    },
    /// It did not finish; its own `{error: {code, message}}`, or one made from what it said.
    Failed { error: Value },
}

pub struct Runner {
    exe: PathBuf,
    roots: Roots,
    max_approve: Micros,
    level: Level,
    /// Held while a command runs, so commands never overlap.
    busy: Mutex<()>,
}

impl Runner {
    /// `exe` is the `topslate` program; `max_approve` is the most one call may approve.
    pub fn new(exe: PathBuf, roots: Roots, max_approve: Micros) -> Runner {
        Runner {
            exe,
            roots,
            max_approve,
            level: Level::Make,
            busy: Mutex::new(()),
        }
    }

    /// The same runner at another autonomy level (the default is `Make`: it may generate and render).
    pub fn at_level(mut self, level: Level) -> Runner {
        self.level = level;
        self
    }

    pub fn level(&self) -> Level {
        self.level
    }

    pub fn roots(&self) -> &Roots {
        &self.roots
    }

    pub fn max_approve(&self) -> Micros {
        self.max_approve
    }

    /// Checks a call and runs it.
    pub fn call(&self, tool: Tool, args: &ToolArgs) -> Result<Outcome, CallError> {
        let line = command_line_at(tool, args, &self.roots, self.max_approve, self.level)?;
        self.start(&line)
    }

    /// Runs a command that was already checked, after checking its project once more: the project
    /// could have been swapped for a link since.
    pub fn start(&self, line: &CommandLine) -> Result<Outcome, CallError> {
        let _one_at_a_time = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(project) = &line.project {
            self.roots.recheck(project)?;
        }
        let output = Command::new(&self.exe)
            .args(&line.argv)
            .stdin(Stdio::null())
            .output()
            .map_err(|e| {
                CallError::Refused(format!("the topslate program could not be started: {e}"))
            })?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let answer: Option<Value> = serde_json::from_str(stdout.trim()).ok();
        let needs_approval = answer
            .as_ref()
            .filter(|v| v["error"]["code"] == "needs_approval")
            .cloned();
        Ok(match (output.status.success(), answer, needs_approval) {
            (true, Some(value), _) => Outcome::Done(value),
            (false, _, Some(error)) => Outcome::NeedsApproval {
                estimate: error["error"]["estimate"].as_i64(),
                message: error["error"]["message"]
                    .as_str()
                    .unwrap_or("approval is needed")
                    .to_string(),
                error,
            },
            (false, Some(error), None) if error.get("error").is_some() => Outcome::Failed { error },
            (success, _, _) => {
                let tail = String::from_utf8_lossy(&output.stderr);
                let tail = tail.trim();
                // The cut must fall between characters: the output may be in any script.
                let mut from = tail.len().saturating_sub(STDERR_KEPT);
                while !tail.is_char_boundary(from) {
                    from += 1;
                }
                let tail = &tail[from..];
                let what = if success {
                    "The command finished but its answer was not JSON.".to_string()
                } else {
                    format!("The command stopped ({}).", output.status)
                };
                Outcome::Failed {
                    error: json!({ "error": { "code": "failed", "message": format!("{what} {tail}").trim_end() } }),
                }
            }
        })
    }
}
