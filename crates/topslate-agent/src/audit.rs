//! The record of a run, as lines in a file: every model message, tool call, decision and cost, one
//! JSON object a line, in order, numbered, each with the time. Secrets are removed from every line
//! before it is written (the keys the caller registered, and anything shaped like a key). A line is
//! flushed as it is written, and the loop does not act on a call, or go on, until the line for it is
//! kept: a run that cannot be recorded stops.
//!
//! The file holds the conversation, so only the person who ran it may read it (mode 600), and it is
//! always a new file (`create_new`): an existing file, or a link planted at its name, is never
//! written to.

use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use topslate_secrets::Redactor;

use crate::model::{Message, ToolCall};
use crate::observer::{Event, Observer};
use crate::run::Outcome;

pub struct AuditLog {
    out: Box<dyn Write + Send>,
    redactor: Redactor,
    seq: u64,
    kept: bool,
    path: Option<PathBuf>,
}

impl AuditLog {
    /// A new file `agent-<time>-<n>.jsonl` in `dir` (a project's `logs` folder). An error when it
    /// cannot be made: there is then no run without a record.
    pub fn create(dir: &Path, redactor: Redactor) -> std::io::Result<AuditLog> {
        let at = now_ms();
        for n in 0..1000 {
            let path = dir.join(format!("agent-{at}-{n}.jsonl"));
            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&path)
            {
                Ok(file) => {
                    return Ok(AuditLog {
                        out: Box::new(file),
                        redactor,
                        seq: 0,
                        kept: true,
                        path: Some(path),
                    });
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(std::io::Error::other(
            "no free name for the audit log in this folder",
        ))
    }

    /// A log that writes to `out` (for tests, or a place that is not a file).
    pub fn to_writer(out: Box<dyn Write + Send>, redactor: Redactor) -> AuditLog {
        AuditLog {
            out,
            redactor,
            seq: 0,
            kept: true,
            path: None,
        }
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn outcome_json(outcome: &Outcome) -> Value {
    match outcome {
        Outcome::Done { answer } => json!({"kind": "done", "answer": answer}),
        Outcome::StepLimit => json!({"kind": "step_limit"}),
        Outcome::Refused { rule, reason, step } => {
            json!({"kind": "refused", "rule": rule, "reason": reason, "step": step})
        }
        Outcome::NeedsPerson { price, message } => {
            json!({"kind": "needs_person", "price": price, "message": message})
        }
        Outcome::BudgetUsed => json!({"kind": "budget_used"}),
        Outcome::Looping => json!({"kind": "looping"}),
        Outcome::ModelFailed { reason } => json!({"kind": "model_failed", "reason": reason}),
        Outcome::Cancelled => json!({"kind": "cancelled"}),
    }
}

/// The conversation a log records, for a chat that goes on from it: each `started` is the person's
/// words, each `model` the model's, each `tool_called` and `tool_ended` a call and its answer. A call
/// with no answer in the log (the run ended before it was made) is left out, as it is when the
/// conversation is handed back. What a vendor wants sent back unchanged (its reasoning) is not in a
/// log, so the rebuilt messages carry none.
pub fn history_from_log(text: &str) -> Result<Vec<Message>, String> {
    let mut messages: Vec<Message> = Vec::new();
    let mut turn = Turn::default();
    for (i, line) in text.lines().enumerate() {
        let at = i + 1;
        let value: Value = serde_json::from_str(line)
            .map_err(|e| format!("line {at} of the log is not JSON: {e}"))?;
        let text_of = |key: &str| value[key].as_str().unwrap_or_default().to_string();
        match value["event"].as_str() {
            Some("started") => {
                turn.finish(&mut messages);
                messages.push(Message::User(text_of("task")));
            }
            Some("model") => {
                turn.finish(&mut messages);
                if value["calls"].as_u64().unwrap_or(0) == 0 {
                    messages.push(Message::Assistant {
                        text: text_of("text"),
                        calls: Vec::new(),
                        vendor: None,
                    });
                } else {
                    turn.asked = Some((text_of("text"), Vec::new()));
                }
            }
            Some("tool_called") => {
                if let Some((_, calls)) = turn.asked.as_mut() {
                    calls.push(ToolCall {
                        id: text_of("id"),
                        name: text_of("name"),
                        arguments: value["arguments"].clone(),
                    });
                }
            }
            Some("tool_ended") => turn.answers.push(Message::ToolResult {
                call_id: text_of("id"),
                text: text_of("text"),
                is_error: text_of("kind") != "done",
            }),
            Some("ended") => turn.finish(&mut messages),
            other => {
                return Err(format!(
                    "line {at} of the log is an event this program does not know: {}",
                    other.unwrap_or("(none)")
                ));
            }
        }
    }
    turn.finish(&mut messages);
    Ok(messages)
}

/// The model's turn that asked for tools, and the answers that came back, until the turn is over.
#[derive(Default)]
struct Turn {
    asked: Option<(String, Vec<ToolCall>)>,
    answers: Vec<Message>,
}

impl Turn {
    /// Adds the turn to the conversation: the calls that were answered, then the answers.
    fn finish(&mut self, messages: &mut Vec<Message>) {
        if let Some((text, mut calls)) = self.asked.take() {
            let answered = |id: &str| {
                self.answers
                    .iter()
                    .any(|m| matches!(m, Message::ToolResult { call_id, .. } if call_id == id))
            };
            calls.retain(|c| answered(&c.id));
            if !calls.is_empty() || !text.is_empty() {
                messages.push(Message::Assistant {
                    text,
                    calls,
                    vendor: None,
                });
            }
        }
        messages.append(&mut self.answers);
    }
}

/// An event as the object that is written (without the number and the time, which the log adds).
pub fn event_json(event: &Event) -> Value {
    match event {
        Event::Started {
            task,
            level,
            prompt_version,
        } => {
            json!({"event": "started", "task": task, "level": level, "prompt_version": prompt_version})
        }
        Event::Model {
            step,
            text,
            calls,
            tokens_in,
            tokens_out,
            cost,
        } => json!({
            "event": "model", "step": step, "text": text, "calls": calls,
            "tokens_in": tokens_in, "tokens_out": tokens_out, "cost": cost.0,
        }),
        Event::ToolCalled {
            step,
            id,
            name,
            arguments,
        } => {
            json!({"event": "tool_called", "step": step, "id": id, "name": name, "arguments": arguments})
        }
        Event::ToolEnded {
            step,
            id,
            kind,
            rule,
            text,
        } => {
            json!({"event": "tool_ended", "step": step, "id": id, "kind": kind, "rule": rule, "text": text})
        }
        Event::Ended {
            outcome,
            steps,
            model_cost,
        } => {
            json!({"event": "ended", "outcome": outcome_json(outcome), "steps": steps, "model_cost": model_cost.0})
        }
    }
}

impl Observer for AuditLog {
    fn event(&mut self, event: Event) {
        if !self.kept {
            return;
        }
        self.seq += 1;
        let mut line = event_json(&event);
        line["seq"] = json!(self.seq);
        line["at_ms"] = json!(now_ms());
        // The whole line is cleaned, so a key cannot hide in any field.
        let text = self.redactor.redact(&line.to_string());
        // One write for the whole line, so a line is never half there.
        let written = self
            .out
            .write_all(format!("{text}\n").as_bytes())
            .and_then(|()| self.out.flush());
        if written.is_err() {
            self.kept = false;
        }
    }

    fn healthy(&self) -> bool {
        self.kept
    }
}
