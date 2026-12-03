//! `topslate chat`, run as a person would run it: input on standard input, a small text server on this
//! computer standing in for the model (it answers from a script and keeps what it was sent), the real
//! `topslate` commands behind the tools with stand-in providers. Nothing is spent.

use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::time::Duration;

use assert_cmd::Command;
use serde_json::{Value, json};

const SPEC: &str = include_str!("../../topslate-spec/tests/fixtures/prototype.video.spec.md");

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn studio() -> Command {
    let mut command = assert_cmd::cargo::cargo_bin_cmd!("topslate");
    command
        .env("TOPSLATE_FFMPEG_DIR", root().join("tools/ffmpeg/out/bin"))
        .env("TOPSLATE_KEYCHAIN", "off")
        .timeout(Duration::from_secs(120));
    command
}

struct Work {
    _tmp: tempfile::TempDir,
    project: PathBuf,
}

fn work() -> Work {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().canonicalize().unwrap();
    let spec = dir.join("batteries.video.spec.md");
    fs::write(&spec, SPEC).unwrap();
    let project = dir.join("batteries.topslate");
    let made = studio()
        .arg("new")
        .arg(&project)
        .arg("--spec")
        .arg(&spec)
        .output()
        .unwrap();
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    Work { _tmp: tmp, project }
}

/// One answer of the pretend model: some words and calls of tools.
fn says(text: &str) -> Value {
    reply(text, &[])
}

fn calls(text: &str, tools: &[(&str, Value)]) -> Value {
    reply(text, tools)
}

fn reply(text: &str, tools: &[(&str, Value)]) -> Value {
    let calls: Vec<Value> = tools
        .iter()
        .enumerate()
        .map(|(i, (name, arguments))| json!({"id": format!("call_{i}"), "type": "function", "function": {"name": name, "arguments": arguments.to_string()}}))
        .collect();
    let mut message = json!({"role": "assistant", "content": if text.is_empty() { Value::Null } else { json!(text) }});
    if !calls.is_empty() {
        message["tool_calls"] = json!(calls);
    }
    json!({"id": "x", "object": "chat.completion", "model": "m",
        "choices": [{"index": 0, "message": message, "finish_reason": if tools.is_empty() { "stop" } else { "tool_calls" }}],
        "usage": {"prompt_tokens": 100, "completion_tokens": 20}})
}

/// A text server on this computer that answers request number n with `script[n]` (the last one
/// again when the script runs out) and keeps what it was sent.
fn model_server(script: Vec<Value>) -> (String, Receiver<Value>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (sent, received) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for (n, stream) in listener.incoming().enumerate() {
            let Ok(mut stream) = stream else { break };
            let mut raw = Vec::new();
            let mut chunk = [0u8; 8192];
            let (head_end, length) = loop {
                let got = stream.read(&mut chunk).unwrap_or(0);
                if got == 0 {
                    break (0, 0);
                }
                raw.extend_from_slice(&chunk[..got]);
                if let Some(at) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                    let head = String::from_utf8_lossy(&raw[..at]).to_lowercase();
                    let length = head
                        .lines()
                        .find_map(|l| l.strip_prefix("content-length:"))
                        .and_then(|v| v.trim().parse::<usize>().ok())
                        .unwrap_or(0);
                    break (at + 4, length);
                }
            };
            while raw.len() < head_end + length {
                let got = stream.read(&mut chunk).unwrap_or(0);
                if got == 0 {
                    break;
                }
                raw.extend_from_slice(&chunk[..got]);
            }
            let body: Value =
                serde_json::from_slice(&raw[head_end.min(raw.len())..]).unwrap_or(Value::Null);
            let _ = sent.send(body);
            let answer = script.get(n).or(script.last()).unwrap().to_string();
            let reply = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{answer}",
                answer.len()
            );
            let _ = stream.write_all(reply.as_bytes());
        }
    });
    (format!("http://127.0.0.1:{port}/v1/"), received)
}

fn chat(w: &Work, url: &str, extra: &[&str], input: &str) -> std::process::Output {
    studio()
        .env("TOPSLATE_TEXT_PROVIDER_URL", url)
        .arg("chat")
        .arg(&w.project)
        .args(["--with", "openai-compatible", "--profile", "local"])
        .args(extra)
        .write_stdin(input)
        .output()
        .unwrap()
}

fn out(o: &std::process::Output) -> String {
    String::from_utf8_lossy(&o.stdout).to_string()
}

fn err(o: &std::process::Output) -> String {
    String::from_utf8_lossy(&o.stderr).to_string()
}

fn logs(w: &Work) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(w.project.join("logs"))
        .map(|d| {
            d.map(|e| e.unwrap().path())
                .filter(|p| p.to_string_lossy().contains("agent-"))
                .collect()
        })
        .unwrap_or_default();
    found.sort();
    found
}

fn requests(received: &Receiver<Value>) -> Vec<Value> {
    received.try_iter().collect()
}

#[test]
fn a_turn_shows_the_plan_runs_the_real_tool_prints_the_answer_and_leaves_a_log() {
    let w = work();
    let (url, received) = model_server(vec![
        calls(
            "I'll look at the project first.",
            &[("status", json!({"project": "."}))],
        ),
        says("The project has four scenes."),
    ]);
    let output = chat(&w, &url, &[], "how is the project?\nexit\n");
    assert!(output.status.success(), "{}", err(&output));
    let (said, shown) = (out(&output), err(&output));
    // The plan comes before the action, the answer after it.
    assert!(
        said.find("I'll look at the project first.").unwrap()
            < said.find("The project has four scenes.").unwrap(),
        "{said}"
    );
    assert!(shown.contains("status"), "the tool call is shown: {shown}");
    // The model was told where it is, and what the tool really said reached it.
    let sent = requests(&received);
    assert_eq!(sent.len(), 2);
    let system = sent[0]["messages"][0]["content"].as_str().unwrap();
    assert!(
        system.contains("the project is `.`") && system.contains("make ("),
        "{system}"
    );
    let last = sent[1]["messages"].as_array().unwrap().last().unwrap();
    assert_eq!(last["role"], "tool");
    assert!(
        last["content"]
            .as_str()
            .unwrap()
            .contains("Why Solid-State Batteries"),
        "{last}"
    );
    // One private log of the whole session, in the project's logs folder.
    let files = logs(&w);
    assert_eq!(files.len(), 1, "{files:?}");
    assert_eq!(
        fs::metadata(&files[0]).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let text = fs::read_to_string(&files[0]).unwrap();
    assert!(text.contains("\"event\":\"started\"") && text.contains("\"event\":\"ended\""));
    assert!(
        shown.contains(&files[0].file_name().unwrap().to_string_lossy().to_string()),
        "the log is named: {shown}"
    );
}

#[test]
fn a_refusal_ends_that_request_with_the_rule_said_and_the_chat_goes_on() {
    let w = work();
    let before = fs::read(w.project.join("video.spec.md")).unwrap();
    let (url, received) = model_server(vec![
        calls(
            "I'll rewrite scene two.",
            &[(
                "spec_write",
                json!({"project": ".", "content": SPEC.replacen("Conventional", "Ordinary", 1)}),
            )],
        ),
        says("Understood; I only read."),
    ]);
    let output = chat(
        &w,
        &url,
        &["--level", "0"],
        "reword scene two\nwhat can you do?\nexit\n",
    );
    assert!(output.status.success(), "{}", err(&output));
    let shown = format!("{}{}", out(&output), err(&output));
    assert!(
        shown.contains("level-too-low") && shown.contains("Stopped"),
        "{shown}"
    );
    assert_eq!(fs::read(w.project.join("video.spec.md")).unwrap(), before);
    // The second request is answered in the same conversation: the refusal is in it.
    let sent = requests(&received);
    assert_eq!(sent.len(), 2);
    let texts: String = sent[1]["messages"].to_string();
    assert!(
        texts.contains("reword scene two")
            && texts.contains("what can you do?")
            && texts.contains("needs level 1"),
        "{texts}"
    );
    assert!(shown.contains("Understood; I only read."));
}

#[test]
fn a_price_is_shown_and_nothing_is_made_until_the_person_says_yes() {
    let generate = json!({"project": ".", "stand_in": "priced"});
    // Declined.
    let w = work();
    let (url, _) = model_server(vec![
        calls(
            "I'll make the pictures and voices.",
            &[("generate", generate.clone())],
        ),
        says("Then nothing is made."),
    ]);
    let output = chat(&w, &url, &[], "make the video\nno\nexit\n");
    assert!(output.status.success(), "{}", err(&output));
    let shown = format!("{}{}", out(&output), err(&output));
    assert!(shown.contains("This would spend about $"), "{shown}");
    assert!(
        shown.contains("not approved") || shown.contains("Not approved"),
        "{shown}"
    );
    assert_eq!(
        fs::read_dir(w.project.join("media")).map_or(0, |d| d.count()),
        0,
        "nothing was made"
    );

    // Approved: the loop gives the approval to the next `generate`, and the stand-in makes the files.
    let w = work();
    let (url, received) = model_server(vec![
        calls(
            "I'll make the pictures and voices.",
            &[("generate", generate.clone())],
        ),
        calls("Going ahead.", &[("generate", generate)]),
        says("Everything is made."),
    ]);
    let output = chat(&w, &url, &[], "make the video\nyes\nexit\n");
    assert!(output.status.success(), "{}", err(&output));
    let shown = format!("{}{}", out(&output), err(&output));
    assert!(shown.contains("Everything is made."), "{shown}");
    assert!(
        fs::read_dir(w.project.join("media")).unwrap().count() > 0,
        "the stand-in made the files"
    );
    // The person's words, not the model's, said yes: the model was told they approved.
    let sent = requests(&received);
    assert!(
        sent[1]["messages"]
            .to_string()
            .contains("approved the price"),
        "{}",
        sent[1]["messages"]
    );
}

#[test]
fn a_yes_never_approves_more_than_the_ceiling_even_when_the_price_is_rounded_up() {
    let generate = json!({"project": ".", "stand_in": "priced"});
    // First learn the price (declined).
    let w = work();
    let (url, _) = model_server(vec![
        calls("Making it.", &[("generate", generate.clone())]),
        says("ok"),
    ]);
    let output = chat(&w, &url, &[], "make the video\nno\nexit\n");
    let shown = format!("{}{}", out(&output), err(&output));
    let price: String = shown
        .split("This would spend about $")
        .nth(1)
        .unwrap()
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let price = price.trim_end_matches('.');
    let (whole, part) = price.split_once('.').unwrap();
    assert!(
        part.len() > 2 && part[2..].chars().any(|c| c != '0'),
        "the test needs a price that is not whole cents: {price}"
    );
    // A ceiling just above the price and below the next cent: 0.7808 gives 0.781.
    let third = part.as_bytes()[2] - b'0';
    assert!(third < 9, "{price}");
    let ceiling = format!("{whole}.{}{}", &part[..2], third + 1);

    let w = work();
    let (url, _) = model_server(vec![
        calls("Making it.", &[("generate", generate.clone())]),
        calls("Going ahead.", &[("generate", generate)]),
        says("Everything is made."),
    ]);
    let output = chat(
        &w,
        &url,
        &["--max-approve", &ceiling],
        "make the video\nyes\nexit\n",
    );
    let shown = format!("{}{}", out(&output), err(&output));
    assert!(shown.contains("Everything is made."), "{shown}");
    assert!(!shown.contains("approval-above-ceiling"), "{shown}");
    assert!(
        fs::read_dir(w.project.join("media")).unwrap().count() > 0,
        "the stand-in made the files"
    );
}

#[test]
fn a_price_above_what_may_be_approved_is_not_even_offered() {
    let w = work();
    let (url, _) = model_server(vec![
        calls(
            "Making it.",
            &[("generate", json!({"project": ".", "stand_in": "priced"}))],
        ),
        says("ok"),
    ]);
    let output = chat(
        &w,
        &url,
        &["--max-approve", "0.10"],
        "make the video\nyes\nexit\n",
    );
    let shown = format!("{}{}", out(&output), err(&output));
    assert!(shown.contains("--max-approve"), "{shown}");
    assert_eq!(
        fs::read_dir(w.project.join("media")).map_or(0, |d| d.count()),
        0
    );
}

#[test]
fn a_later_chat_goes_on_from_the_log_of_an_earlier_one() {
    let w = work();
    let (url, _) = model_server(vec![says("It has four scenes.")]);
    let first = chat(&w, &url, &[], "how many scenes?\nexit\n");
    assert!(first.status.success(), "{}", err(&first));
    assert_eq!(logs(&w).len(), 1);

    let (url, received) = model_server(vec![says("Yes, four.")]);
    let second = chat(&w, &url, &["--resume", "latest"], "are you sure?\nexit\n");
    assert!(second.status.success(), "{}", err(&second));
    assert!(err(&second).contains("Going on from"), "{}", err(&second));
    let sent = requests(&received);
    let messages = sent[0]["messages"].to_string();
    for must in ["how many scenes?", "It has four scenes.", "are you sure?"] {
        assert!(messages.contains(must), "{must}: {messages}");
    }
    // Two sessions, two logs; the first is left as it was.
    assert_eq!(logs(&w).len(), 2);
    // A log that is not one is refused before anything is asked.
    let bad = w.project.join("logs/notes.txt");
    fs::write(&bad, "this is not a log\n").unwrap();
    let refused = chat(&w, &url, &["--resume", bad.to_str().unwrap()], "hi\nexit\n");
    assert_eq!(refused.status.code(), Some(2), "{}", err(&refused));
    assert!(err(&refused).contains("line 1"), "{}", err(&refused));
}

#[test]
fn what_cannot_be_started_is_said_before_anything_is_asked() {
    let w = work();
    let (url, received) = model_server(vec![says("never")]);
    // No JSON: it is a conversation.
    let json = studio()
        .env("TOPSLATE_TEXT_PROVIDER_URL", &url)
        .args(["--json", "chat"])
        .arg(&w.project)
        .args(["--with", "openai-compatible", "--profile", "local"])
        .write_stdin("hi\n")
        .output()
        .unwrap();
    assert_eq!(json.status.code(), Some(2));
    // A folder that is not a project.
    let folder = tempfile::tempdir().unwrap();
    let not = studio()
        .arg("chat")
        .arg(folder.path())
        .args(["--with", "openai-compatible", "--profile", "local"])
        .write_stdin("hi\n")
        .output()
        .unwrap();
    assert_eq!(not.status.code(), Some(2));
    assert!(err(&not).contains("not a project"), "{}", err(&not));
    // A text service needs its profile; an unknown one is listed against; the model's key must exist.
    let noprofile = studio()
        .arg("chat")
        .arg(&w.project)
        .args(["--with", "openai-compatible"])
        .write_stdin("hi\n")
        .output()
        .unwrap();
    assert_eq!(noprofile.status.code(), Some(2));
    assert!(
        err(&noprofile).contains("--profile") && err(&noprofile).contains("local"),
        "{}",
        err(&noprofile)
    );
    let nokey = studio()
        .arg("chat")
        .arg(&w.project)
        .args(["--with", "anthropic"])
        .write_stdin("hi\n")
        .output()
        .unwrap();
    assert_eq!(nokey.status.code(), Some(1));
    assert!(
        err(&nokey).contains("topslate key set anthropic"),
        "{}",
        err(&nokey)
    );
    let nokey = studio()
        .arg("chat")
        .arg(&w.project)
        .args(["--with", "gemini"])
        .write_stdin("hi\n")
        .output()
        .unwrap();
    assert_eq!(nokey.status.code(), Some(1));
    assert!(
        err(&nokey).contains("topslate key set gemini"),
        "{}",
        err(&nokey)
    );
    // A level that does not exist.
    let level = studio()
        .arg("chat")
        .arg(&w.project)
        .args(["--with", "gemini", "--level", "3"])
        .output()
        .unwrap();
    assert_eq!(level.status.code(), Some(2));
    // None of this reached the model.
    assert!(requests(&received).is_empty());
    assert!(
        logs(&w).is_empty(),
        "no run was started, so no log was made"
    );
}
