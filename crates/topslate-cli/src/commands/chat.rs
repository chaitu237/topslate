//! `topslate chat`: a conversation with an assistant about one project.
//!
//! The assistant is the agent loop (`topslate-agent`) over the same ten tools, folder guard and
//! policy as `topslate mcp`, with the project folder as its only folder. What it plans is printed
//! before it acts (the words it says come before its calls). It is never given a way to approve
//! money: when a `generate` would spend, the price is shown and the person is asked; only their
//! "yes" lets the next `generate` through, once. Everything is recorded in the project's `logs`
//! folder, and a later chat can go on from a log.

use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tokio::io::{AsyncBufReadExt, BufReader};
use topslate_agent::{
    Agent, AnthropicChat, AuditLog, CancelFlag, ChatModel, Event, GeminiChat, Limits, Observer,
    OpenAiChat, Outcome, RunOptions, Task, history_from_log,
};
use topslate_core::Micros;
use topslate_data::Data;
use topslate_mcp::{Level, Roots, Runner};
use topslate_providers::anthropic::Anthropic;
use topslate_providers::gemini::Gemini;
use topslate_secrets::Redactor;

use super::key;
use crate::args::{ChatModelKind, KeyProvider};
use crate::output::Failure;

/// Prints what happens as it happens, and passes every event to the record.
struct Console<'a> {
    log: &'a mut AuditLog,
}

impl Observer for Console<'_> {
    fn event(&mut self, event: Event) {
        match &event {
            // The model's words: its plan before a call, its answer after.
            Event::Model { text, .. } if !text.trim().is_empty() => println!("{}", text.trim()),
            Event::ToolCalled {
                name, arguments, ..
            } => {
                let shown = arguments.to_string();
                let cut: String = shown.chars().take(120).collect();
                eprintln!("  -> {name} {cut}");
            }
            Event::ToolEnded { kind, rule, .. } => match rule {
                Some(rule) => eprintln!("  <- {kind} ({rule})"),
                None => eprintln!("  <- {kind}"),
            },
            _ => {}
        }
        self.log.event(event);
    }

    fn healthy(&self) -> bool {
        self.log.healthy()
    }
}

/// The model that answers, with its key (registered with the redactor so no log shows it).
fn model_for(
    with: ChatModelKind,
    profile: Option<&str>,
    model: Option<&str>,
    data: &Data,
    redactor: &mut Redactor,
) -> Result<Arc<dyn ChatModel>, Failure> {
    let needs_key = |slot: &key::Slot| {
        Failure::Failed(format!(
            "No {} API key is stored.\nAdd one with: {}",
            slot.label, slot.command
        ))
    };
    match with {
        ChatModelKind::Gemini => {
            if profile.is_some() {
                return Err(Failure::Usage(
                    "`--profile` is only for `--with openai-compatible`.".into(),
                ));
            }
            let slot = key::slot(KeyProvider::Gemini, None, data)?;
            let secret = key::load()?.ok_or_else(|| needs_key(&slot))?;
            redactor.register(&secret);
            let mut file = data.gemini.clone();
            if let Some(name) = model {
                file = file.with_text_model(name).ok_or_else(|| {
                    Failure::Usage(format!(
                        "`{name}` is not a Gemini text model this program has a price for: {}.",
                        data.gemini.text_model_names().join(", ")
                    ))
                })?;
            }
            let gemini =
                Gemini::new(file, secret, None).map_err(|e| Failure::Failed(e.to_string()))?;
            Ok(Arc::new(GeminiChat::new(gemini)))
        }
        ChatModelKind::Anthropic => {
            if profile.is_some() {
                return Err(Failure::Usage(
                    "`--profile` is only for `--with openai-compatible`.".into(),
                ));
            }
            let slot = key::slot(KeyProvider::Anthropic, None, data)?;
            let secret = key::load_named(&slot.keychain_name)?.ok_or_else(|| needs_key(&slot))?;
            redactor.register(&secret);
            let client = Anthropic::new(data.anthropic.clone(), model, secret, None)
                .map_err(|e| Failure::Usage(e.to_string()))?;
            Ok(Arc::new(AnthropicChat::new(client)))
        }
        ChatModelKind::OpenaiCompatible => {
            let name = profile.ok_or_else(|| {
                Failure::Usage(format!(
                    "`--with openai-compatible` needs `--profile NAME`. The ones in data/providers/openai-compatible.toml are: {}.",
                    data.compatible.names().join(", ")
                ))
            })?;
            let service = super::text_service(name, model, data, redactor)?;
            Ok(Arc::new(OpenAiChat::new(service)))
        }
    }
}

/// The newest log in a folder, for `--resume latest`.
fn latest_log(logs: &Path) -> Option<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(logs)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("agent-") && n.ends_with(".jsonl"))
        })
        .collect();
    found.sort();
    found.pop()
}

/// What the person typed, or `None` when the input is over or they asked to leave.
async fn ask<R: tokio::io::AsyncBufRead + Unpin>(
    input: &mut tokio::io::Lines<R>,
    prompt: &str,
    interactive: bool,
) -> Option<String> {
    loop {
        if interactive {
            eprint!("{prompt}");
        }
        let line = input.next_line().await.ok()??;
        let line = line.trim().to_string();
        if line.is_empty() {
            continue;
        }
        return Some(line);
    }
}

fn leaving(line: &str) -> bool {
    matches!(
        line.to_lowercase().as_str(),
        "exit" | "quit" | "/exit" | "/quit"
    )
}

#[allow(clippy::too_many_arguments)]
pub async fn run(
    json: bool,
    project_dir: &Path,
    with: ChatModelKind,
    profile: Option<&str>,
    model: Option<&str>,
    level: u8,
    max_approve: Micros,
    resume: Option<&str>,
) -> Result<(), Failure> {
    if json {
        return Err(Failure::Usage(
            "`topslate chat` is a conversation and has no --json.".into(),
        ));
    }
    let project = std::fs::canonicalize(project_dir)
        .ok()
        .filter(|p| p.is_dir() && p.join("project.db").is_file())
        .ok_or_else(|| {
            Failure::Usage(format!(
                "`{}` is not a project folder.",
                project_dir.display()
            ))
        })?;
    let data = super::data()?;
    let mut redactor = Redactor::default();
    let model = model_for(with, profile, model, &data, &mut redactor)?;
    let level = Level::from_number(level)
        .ok_or_else(|| Failure::Usage(format!("`{level}` is not an autonomy level")))?;

    // Going on from an earlier chat: read it first, so a bad log stops everything before a new one starts.
    let logs = project.join("logs");
    let (mut history, resumed_from) = match resume {
        None => (Vec::new(), None),
        Some(which) => {
            let path = if which == "latest" {
                latest_log(&logs).ok_or_else(|| {
                    Failure::Usage("There is no earlier chat in this project to go on from.".into())
                })?
            } else {
                PathBuf::from(which)
            };
            let text = std::fs::read_to_string(&path).map_err(|e| {
                Failure::Usage(format!("The log `{}` cannot be read: {e}", path.display()))
            })?;
            let messages = history_from_log(&text).map_err(|e| {
                Failure::Usage(format!("`{}` is not a chat log: {e}", path.display()))
            })?;
            (messages, Some(path))
        }
    };

    let program = std::env::current_exe().map_err(|e| {
        Failure::Failed(format!(
            "this program cannot find itself to run its tools: {e}"
        ))
    })?;
    let roots =
        Roots::new(std::slice::from_ref(&project)).map_err(|e| Failure::Usage(e.to_string()))?;
    let runner = Runner::new(program, roots, max_approve).at_level(level);
    let agent = Agent {
        runner: Arc::new(runner),
        model,
        limits: Limits::from_data(&data),
        data: data.clone(),
    };
    std::fs::create_dir_all(&logs)
        .map_err(|e| Failure::Failed(format!("The logs folder could not be made: {e}")))?;
    let mut log = AuditLog::create(&logs, redactor).map_err(|e| {
        Failure::Failed(format!("The record of this chat could not be started: {e}"))
    })?;

    let interactive = std::io::stdin().is_terminal();
    let name = project
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    eprintln!(
        "Chat about {name} at level {} ({}). Say what you want; `exit` ends. Recording to {}.",
        level.number(),
        level.name(),
        log.path()
            .and_then(|p| p.file_name())
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
    );
    if let Some(path) = &resumed_from {
        eprintln!(
            "Going on from {} ({} messages).",
            path.display(),
            history.len()
        );
    }
    let suffix = agent.data.prompts.chat.fill(&[("project", ".")]);
    let mut input = BufReader::new(tokio::io::stdin()).lines();

    while let Some(line) = ask(&mut input, "you> ", interactive).await {
        if leaving(&line) {
            break;
        }
        let mut text = line;
        let mut approval: Option<Micros> = None;
        loop {
            let cancel = CancelFlag::default();
            let watcher = {
                let flag = cancel.clone();
                tokio::spawn(async move {
                    let _ = tokio::signal::ctrl_c().await;
                    flag.cancel();
                })
            };
            let report = agent
                .run_with(
                    RunOptions {
                        history: std::mem::take(&mut history),
                        system_suffix: suffix.clone(),
                    },
                    Task {
                        text: text.clone(),
                        approval,
                    },
                    &mut Console { log: &mut log },
                    &cancel,
                )
                .await;
            watcher.abort();
            history = report.messages;
            match report.outcome {
                Outcome::Done { .. } => break,
                Outcome::NeedsPerson { price, message } => {
                    let Some(price) = price.map(Micros) else {
                        println!("{message}");
                        break;
                    };
                    if price > max_approve {
                        println!(
                            "{message}\nThat is more than the {max_approve} one approval may be in this chat (--max-approve). Nothing was spent."
                        );
                        break;
                    }
                    // Rounded up to the cent, but never past what one approval may be.
                    let upto = Micros((price.0 + 9_999) / 10_000 * 10_000).min(max_approve);
                    println!(
                        "{message}\nType yes to approve up to {upto} (anything else declines)"
                    );
                    match ask(&mut input, "approve? ", interactive).await {
                        Some(answer) if answer.eq_ignore_ascii_case("yes") => {
                            text = "The person approved the price. Go ahead.".to_string();
                            approval = Some(upto);
                        }
                        Some(other) if leaving(&other) => return Ok(()),
                        _ => {
                            println!("Not approved. Nothing was spent.");
                            break;
                        }
                    }
                }
                Outcome::Refused { rule, reason, .. } => {
                    println!(
                        "Stopped: {reason} (rule: {rule}). The assistant is not asked again for this request."
                    );
                    break;
                }
                Outcome::StepLimit => {
                    println!("Stopped: the assistant used all its steps for one request.");
                    break;
                }
                Outcome::BudgetUsed => {
                    println!(
                        "Stopped: the assistant's own cost for this request reached its limit."
                    );
                    break;
                }
                Outcome::Looping => {
                    println!("Stopped: the assistant kept asking for the same thing.");
                    break;
                }
                Outcome::ModelFailed { reason } => {
                    println!("The model could not answer: {reason}");
                    break;
                }
                Outcome::Cancelled => {
                    println!("Stopped by you.");
                    break;
                }
            }
        }
    }
    Ok(())
}
