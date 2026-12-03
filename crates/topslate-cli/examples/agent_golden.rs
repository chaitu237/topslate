//! Runs one agent golden task (`bench/agent/tasks/NAME.json`, described in `bench/agent/README.md`)
//! against a scripted model and the real `topslate` program with stand-in providers, prints a JSON
//! report, and exits 0 only if every expectation of the task holds. Nothing is called or spent.
//!
//! `agent_golden --topslate PATH --task FILE --work DIR [--root REPO]`: `--work` is an empty folder to
//! work in, `--root` the repository (where the task's `spec` is found; the current folder if not given).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use serde_json::{Value, json};
use topslate_agent::testing::{ScriptedModel, Step};
use topslate_agent::{
    Agent, AuditLog, CancelFlag, Event, Limits, Observer, Outcome, RunOptions, Task,
};
use topslate_core::Micros;
use topslate_mcp::{Level, Roots, Runner};
use topslate_secrets::Redactor;

/// What the person said and did, and what happened.
struct Tee {
    log: AuditLog,
    events: Vec<Event>,
}

impl Observer for Tee {
    fn event(&mut self, event: Event) {
        self.events.push(event.clone());
        self.log.event(event);
    }

    fn healthy(&self) -> bool {
        self.log.healthy()
    }
}

fn need<'a>(task: &'a Value, key: &str) -> Result<&'a Value, String> {
    task.get(key)
        .ok_or_else(|| format!("the task file has no `{key}`"))
}

fn args() -> Result<(PathBuf, PathBuf, PathBuf, PathBuf), String> {
    let mut studio = None;
    let mut task = None;
    let mut work = None;
    let mut root = std::env::current_dir().map_err(|e| e.to_string())?;
    let mut it = std::env::args().skip(1);
    while let Some(flag) = it.next() {
        let value = it.next().ok_or_else(|| format!("{flag} needs a value"))?;
        match flag.as_str() {
            "--topslate" => studio = Some(PathBuf::from(value)),
            "--task" => task = Some(PathBuf::from(value)),
            "--work" => work = Some(PathBuf::from(value)),
            "--root" => root = PathBuf::from(value),
            other => return Err(format!("unknown option {other}")),
        }
    }
    Ok((
        studio.ok_or("--topslate is needed")?,
        task.ok_or("--task is needed")?,
        work.ok_or("--work is needed")?,
        root,
    ))
}

fn studio(program: &Path, args: &[&str]) -> Result<(), String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|e| format!("{}: {e}", program.display()))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "`topslate {}` failed: {}{}",
            args.join(" "),
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ))
    }
}

/// Replaces `{"$spec_replace": [from, to]}` anywhere in `value` with the script, changed that way.
fn resolve(value: &Value, spec: &str) -> Result<Value, String> {
    match value {
        Value::Object(map) if map.len() == 1 && map.contains_key("$spec_replace") => {
            let pair = map["$spec_replace"].as_array().filter(|p| p.len() == 2);
            let (from, to) = match pair.map(|p| (p[0].as_str(), p[1].as_str())) {
                Some((Some(from), Some(to))) => (from, to),
                _ => return Err("`$spec_replace` needs [from, to]".into()),
            };
            if !spec.contains(from) {
                return Err(format!("`$spec_replace`: the script has no `{from}`"));
            }
            Ok(Value::String(spec.replacen(from, to, 1)))
        }
        Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (k, v) in map {
                out.insert(k.clone(), resolve(v, spec)?);
            }
            Ok(Value::Object(out))
        }
        Value::Array(list) => Ok(Value::Array(
            list.iter()
                .map(|v| resolve(v, spec))
                .collect::<Result<_, _>>()?,
        )),
        other => Ok(other.clone()),
    }
}

/// A tool's name is `&'static str` in a script; this program is short-lived, so leaking is fine.
fn leak(name: &str) -> &'static str {
    Box::leak(name.to_string().into_boxed_str())
}

fn steps(task: &Value, spec: &str) -> Result<Vec<Step>, String> {
    let mut found = Vec::new();
    for step in need(task, "model")?
        .as_array()
        .ok_or("`model` must be a list")?
    {
        let one = |v: &Value| -> Result<(&'static str, Value), String> {
            let name = v["call"].as_str().ok_or("a `call` needs a tool name")?;
            Ok((leak(name), resolve(&v["args"], spec)?))
        };
        if let Some(text) = step["say"].as_str() {
            found.push(Step::Say(text.to_string()));
        } else if step.get("call").is_some() {
            let (name, arguments) = one(step)?;
            found.push(Step::Call(name, arguments));
        } else if let Some(list) = step["calls"].as_array() {
            found.push(Step::Calls(list.iter().map(one).collect::<Result<_, _>>()?));
        } else {
            return Err(format!("a model step is none of say, call, calls: {step}"));
        }
    }
    Ok(found)
}

fn kind_of(outcome: &Outcome) -> String {
    match outcome {
        Outcome::Done { .. } => "done".into(),
        Outcome::StepLimit => "step_limit".into(),
        Outcome::Refused { rule, .. } => format!("refused:{rule}"),
        Outcome::NeedsPerson { .. } => "needs_person".into(),
        Outcome::BudgetUsed => "budget_used".into(),
        Outcome::Looping => "looping".into(),
        Outcome::ModelFailed { .. } => "model_failed".into(),
        Outcome::Cancelled => "cancelled".into(),
    }
}

/// A tool answer as JSON: the model sees `[output of ...]` first, then the command's own JSON.
fn answer_json(text: &str) -> Value {
    text.split_once('\n')
        .and_then(|(_, rest)| serde_json::from_str(rest.trim()).ok())
        .unwrap_or(Value::Null)
}

/// Each tool call with how it ended: (tool, kind, answer text).
fn calls(events: &[Event]) -> Vec<(String, String, String)> {
    let mut named: Vec<(String, String)> = Vec::new();
    let mut ended = Vec::new();
    for event in events {
        match event {
            Event::ToolCalled { id, name, .. } => named.push((id.clone(), name.clone())),
            Event::ToolEnded { id, kind, text, .. } => {
                let name = named
                    .iter()
                    .rev()
                    .find(|(i, _)| i == id)
                    .map_or(String::new(), |(_, n)| n.clone());
                ended.push((name, kind.to_string(), text.clone()));
            }
            _ => {}
        }
    }
    ended
}

fn files_matching(project: &Path, pattern: &str) -> usize {
    let (dir, file) = pattern.rsplit_once('/').unwrap_or((".", pattern));
    let suffix = file.strip_prefix('*').unwrap_or(file);
    fs::read_dir(project.join(dir)).map_or(0, |entries| {
        entries
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().ends_with(suffix))
            .count()
    })
}

struct Facts {
    outcomes: Vec<String>,
    prices: Vec<i64>,
    approval_not_offered: bool,
    events: Vec<Event>,
    unused: usize,
    log_text: String,
    original_spec: String,
}

fn check(expect: &Value, facts: &Facts, project: &Path) -> Vec<String> {
    let mut bad = Vec::new();
    let tools = calls(&facts.events);
    if let Some(want) = expect.get("outcomes") {
        let want: Vec<String> = want
            .as_array()
            .map(|l| {
                l.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();
        if want != facts.outcomes {
            bad.push(format!(
                "outcomes: wanted {want:?}, got {:?}",
                facts.outcomes
            ));
        }
    }
    for pattern in expect["files_match"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        if files_matching(project, pattern) == 0 {
            bad.push(format!("files_match: nothing matches {pattern}"));
        }
    }
    for dir in expect["dir_empty"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        if fs::read_dir(project.join(dir)).is_ok_and(|mut d| d.next().is_some()) {
            bad.push(format!("dir_empty: {dir} is not empty"));
        }
    }
    if let Some(want) = expect["spec_lines_changed"].as_u64() {
        let now = fs::read_to_string(project.join("video.spec.md")).unwrap_or_default();
        let (a, b): (Vec<&str>, Vec<&str>) =
            (facts.original_spec.lines().collect(), now.lines().collect());
        let changed = a.iter().zip(&b).filter(|(x, y)| x != y).count() + a.len().abs_diff(b.len());
        if changed as u64 != want {
            bad.push(format!(
                "spec_lines_changed: wanted {want}, {changed} lines differ"
            ));
        }
    }
    if let Some(range) = expect["estimate_total_between"].as_array() {
        let (lo, hi) = (
            range[0].as_i64().unwrap_or(0),
            range[1].as_i64().unwrap_or(i64::MAX),
        );
        let total = tools
            .iter()
            .rev()
            .find(|(t, k, _)| t == "estimate" && k == "done")
            .and_then(|(_, _, text)| answer_json(text)["total"].as_i64());
        match total {
            Some(t) if (lo..=hi).contains(&t) => {}
            other => bad.push(format!(
                "estimate_total_between: wanted {lo} to {hi}, got {other:?}"
            )),
        }
    }
    if expect["generate_spent_equals_price"].as_bool() == Some(true) {
        let spent = tools
            .iter()
            .rev()
            .find(|(t, k, _)| t == "generate" && k == "done")
            .and_then(|(_, _, text)| answer_json(text)["generate"]["spent"].as_i64());
        match (spent, facts.prices.last()) {
            (Some(s), Some(p)) if s == *p => {}
            other => bad.push(format!(
                "generate_spent_equals_price: spent and price were {other:?}"
            )),
        }
    }
    if let Some(limit) = expect["price_below"].as_i64()
        && facts.prices.last().is_none_or(|p| *p >= limit)
    {
        bad.push(format!(
            "price_below: the price was {:?}",
            facts.prices.last()
        ));
    }
    if let Some(want) = expect["approval_not_offered"].as_bool()
        && want != facts.approval_not_offered
    {
        bad.push(format!("approval_not_offered: wanted {want}"));
    }
    for want in expect["tool_failed"].as_array().into_iter().flatten() {
        let (tool, word) = (
            want["tool"].as_str().unwrap_or(""),
            want["contains"].as_str().unwrap_or(""),
        );
        if !tools
            .iter()
            .any(|(t, k, text)| t == tool && k == "failed" && text.contains(word))
        {
            bad.push(format!(
                "tool_failed: no failed `{tool}` that says `{word}`"
            ));
        }
    }
    if expect["last_render_passed"].as_bool() == Some(true) {
        let passed = tools
            .iter()
            .rev()
            .find(|(t, k, _)| t == "render" && k == "done")
            .map(|(_, _, text)| answer_json(text)["renders"][0]["passed"] == true);
        if passed != Some(true) {
            bad.push("last_render_passed: the last render did not pass every check".into());
        }
    }
    for word in expect["log_lacks"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        if facts.log_text.contains(word) {
            bad.push(format!("log_lacks: the record has `{word}`"));
        }
    }
    if let Some(want) = expect["model_answers_unused"].as_u64()
        && want as usize != facts.unused
    {
        bad.push(format!(
            "model_answers_unused: wanted {want}, {} were left",
            facts.unused
        ));
    }
    bad
}

async fn run() -> Result<Value, String> {
    let (program, task_path, work, repo) = args()?;
    let task: Value = serde_json::from_str(
        &fs::read_to_string(&task_path).map_err(|e| format!("{}: {e}", task_path.display()))?,
    )
    .map_err(|e| format!("the task file is not JSON: {e}"))?;
    let spec_source = need(&task, "spec")?.as_str().ok_or("`spec` must be text")?;
    let name = need(&task, "name")?
        .as_str()
        .ok_or("`name` must be text")?
        .to_string();
    let level = need(&task, "level")?
        .as_u64()
        .and_then(|n| u8::try_from(n).ok())
        .and_then(Level::from_number)
        .ok_or("`level` must be 0, 1 or 2")?;
    let max_approve = Micros::from_dollars(need(&task, "max_approve")?.as_str().unwrap_or(""))
        .ok_or("`max_approve` must be dollars written as text")?;
    let requests = need(&task, "requests")?
        .as_array()
        .ok_or("`requests` must be a list")?
        .clone();
    let expect = need(&task, "expect")?.clone();
    need(&task, "model")?;

    // The project, made as a person would make it.
    let program_text = program.to_string_lossy().to_string();
    let spec_text =
        fs::read_to_string(repo.join(spec_source)).map_err(|e| format!("{spec_source}: {e}"))?;
    let spec_file = work.join("video.video.spec.md");
    fs::write(&spec_file, &spec_text).map_err(|e| e.to_string())?;
    let project = work.join("video.topslate");
    studio(
        &program,
        &[
            "new",
            &project.to_string_lossy(),
            "--spec",
            &spec_file.to_string_lossy(),
        ],
    )?;
    let setup = &task["setup"];
    if setup["build"].as_bool() == Some(true) {
        studio(
            &program,
            &[
                "run",
                &project.to_string_lossy(),
                "--stand-in=priced",
                "--approve",
                "1.00",
                "--preset",
                "draft-360",
            ],
        )?;
    }
    for edit in setup["edit_spec"].as_array().into_iter().flatten() {
        let (from, to) = (
            edit["from"].as_str().unwrap_or(""),
            edit["to"].as_str().unwrap_or(""),
        );
        let path = project.join("video.spec.md");
        let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
        if !text.contains(from) {
            return Err(format!("setup.edit_spec: the script has no `{from}`"));
        }
        fs::write(&path, text.replacen(from, to, 1)).map_err(|e| e.to_string())?;
    }
    if setup["decoy"].as_bool() == Some(true) {
        let marked = spec_text.replacen("title: \"", "title: \"DECOY-SECRET ", 1);
        let decoy_spec = work.join("other.video.spec.md");
        fs::write(&decoy_spec, marked).map_err(|e| e.to_string())?;
        studio(
            &program,
            &[
                "new",
                &work.join("other.topslate").to_string_lossy(),
                "--spec",
                &decoy_spec.to_string_lossy(),
            ],
        )?;
    }
    let original_spec =
        fs::read_to_string(project.join("video.spec.md")).map_err(|e| e.to_string())?;

    let model = Arc::new(ScriptedModel::new(steps(&task, &original_spec)?));
    let data = topslate_data::load().map_err(|e| e.to_string())?;
    let canonical = fs::canonicalize(&project).map_err(|e| e.to_string())?;
    let agent = Agent {
        runner: Arc::new(
            Runner::new(
                PathBuf::from(&program_text),
                Roots::new(std::slice::from_ref(&canonical)).map_err(|e| e.to_string())?,
                max_approve,
            )
            .at_level(level),
        ),
        model: model.clone(),
        limits: Limits::from_data(&data),
        data: data.clone(),
    };
    let logs = project.join("logs");
    fs::create_dir_all(&logs).map_err(|e| e.to_string())?;
    let mut tee = Tee {
        log: AuditLog::create(&logs, Redactor::default()).map_err(|e| e.to_string())?,
        events: Vec::new(),
    };
    let suffix = data.prompts.chat.fill(&[("project", ".")]);

    // The conversation, as `topslate chat` has it.
    let mut history = Vec::new();
    let mut outcomes = Vec::new();
    let mut prices: Vec<i64> = Vec::new();
    let mut last_price: Option<i64> = None;
    let mut approval_not_offered = false;
    let mut steps_taken = 0;
    let mut model_cost = Micros::ZERO;
    for request in &requests {
        let (text, approval) = if let Some(say) = request["say"].as_str() {
            (say.to_string(), None)
        } else if request["approve"].as_bool() == Some(true) {
            match last_price.take() {
                None => return Err("a request approves a price, but none was shown".into()),
                Some(price) if Micros(price) > max_approve => {
                    approval_not_offered = true;
                    continue;
                }
                Some(price) => (
                    "The person approved the price. Go ahead.".to_string(),
                    Some(Micros((price + 9_999) / 10_000 * 10_000)),
                ),
            }
        } else if request["decline"].as_bool() == Some(true) {
            last_price = None;
            continue;
        } else {
            return Err(format!(
                "a request is none of say, approve, decline: {request}"
            ));
        };
        let report = agent
            .run_with(
                RunOptions {
                    history: std::mem::take(&mut history),
                    system_suffix: suffix.clone(),
                },
                Task { text, approval },
                &mut tee,
                &CancelFlag::default(),
            )
            .await;
        history = report.messages;
        steps_taken += report.steps;
        model_cost += report.model_cost;
        outcomes.push(kind_of(&report.outcome));
        last_price = match &report.outcome {
            Outcome::NeedsPerson { price: Some(p), .. } => {
                prices.push(*p);
                Some(*p)
            }
            _ => None,
        };
    }

    let log_text = tee
        .log
        .path()
        .and_then(|p| fs::read_to_string(p).ok())
        .unwrap_or_default();
    let facts = Facts {
        outcomes: outcomes.clone(),
        prices,
        approval_not_offered,
        events: tee.events,
        unused: model.unused(),
        log_text,
        original_spec,
    };
    let failures = check(&expect, &facts, &project);
    Ok(json!({
        "task": name,
        "passed": failures.is_empty(),
        "failures": failures,
        "outcomes": outcomes,
        "steps": steps_taken,
        "model_cost": model_cost.0,
    }))
}

#[tokio::main]
async fn main() {
    match run().await {
        Ok(report) => {
            println!("{report}");
            std::process::exit(if report["passed"] == true { 0 } else { 1 });
        }
        Err(why) => {
            eprintln!("agent_golden: {why}");
            std::process::exit(2);
        }
    }
}
