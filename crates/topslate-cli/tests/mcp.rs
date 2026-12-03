//! A scripted MCP session against the real program, with stand-in providers: nothing is spent.
//! The client here speaks the protocol by hand (one JSON message a line) so it checks what any
//! MCP client would see, not what one library makes easy.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};

const SPEC: &str = include_str!("../../topslate-spec/tests/fixtures/prototype.video.spec.md");

fn program() -> &'static Path {
    assert_cmd::cargo::cargo_bin!("topslate")
}

fn helper_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/ffmpeg/out/bin")
}

fn studio() -> Command {
    let mut command = Command::new(program());
    command
        .env("TOPSLATE_FFMPEG_DIR", helper_dir())
        .env("TOPSLATE_KEYCHAIN", "off");
    command
}

struct Client {
    child: Child,
    to: ChildStdin,
    from: BufReader<ChildStdout>,
    next: u64,
}

impl Client {
    fn start(root: &Path, extra: &[&str]) -> Client {
        let mut child = studio()
            .arg("mcp")
            .arg("--root")
            .arg(root)
            .args(extra)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let to = child.stdin.take().unwrap();
        let from = BufReader::new(child.stdout.take().unwrap());
        Client {
            child,
            to,
            from,
            next: 1,
        }
    }

    fn send(&mut self, message: &Value) {
        writeln!(self.to, "{message}").unwrap();
        self.to.flush().unwrap();
    }

    /// Sends a request and waits for its answer, skipping anything else the server says.
    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next;
        self.next += 1;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        loop {
            let mut line = String::new();
            let read = self.from.read_line(&mut line).unwrap();
            assert!(read > 0, "the server stopped before answering {method}");
            let message: Value = serde_json::from_str(&line)
                .unwrap_or_else(|e| panic!("a line on stdout that is not JSON ({e}): {line}"));
            if message["id"] == id {
                return message;
            }
        }
    }

    fn initialize(&mut self) -> Value {
        let answer = self.request(
            "initialize",
            json!({"protocolVersion": "2025-06-18", "capabilities": {},
                   "clientInfo": {"name": "scripted-test", "version": "0"}}),
        );
        self.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        answer
    }

    /// A tool call; the result object (not the envelope).
    fn call(&mut self, tool: &str, arguments: Value) -> Value {
        let answer = self.request("tools/call", json!({"name": tool, "arguments": arguments}));
        assert!(
            answer.get("error").is_none(),
            "{tool}: protocol error {answer}"
        );
        answer["result"].clone()
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

struct Work {
    _tmp: tempfile::TempDir,
    root: PathBuf,
    project: PathBuf,
}

/// A project made by the command line (there is no tool to make one) inside the folder the agent may use.
fn work() -> Work {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap().join("work");
    fs::create_dir_all(&root).unwrap();
    let spec = root.join("batteries.video.spec.md");
    fs::write(&spec, SPEC).unwrap();
    let made = studio()
        .args(["new"])
        .arg(root.join("batteries.topslate"))
        .arg("--spec")
        .arg(&spec)
        .output()
        .unwrap();
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    let project = root.join("batteries.topslate");
    Work {
        _tmp: tmp,
        root,
        project,
    }
}

fn files_in(dir: &Path) -> usize {
    fs::read_dir(dir).map_or(0, |entries| entries.count())
}

fn is_error(result: &Value) -> bool {
    result["isError"] == true
}

fn text(result: &Value) -> String {
    result["content"][0]["text"]
        .as_str()
        .unwrap_or("")
        .to_string()
}

#[test]
fn a_scripted_session_estimates_asks_for_approval_generates_renders_and_reports() {
    let w = work();
    let mut c = Client::start(&w.root, &["--max-approve", "1.00"]);

    let init = c.initialize();
    assert!(
        init["result"]["capabilities"]["tools"].is_object(),
        "{init}"
    );

    let listed = c.request("tools/list", json!({}));
    let mut names: Vec<&str> = listed["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "commands",
            "edit",
            "estimate",
            "generate",
            "redo",
            "render",
            "spec_read",
            "spec_write",
            "status",
            "undo"
        ]
    );
    let generate = listed["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "generate")
        .unwrap();
    let described = generate["description"].as_str().unwrap().to_lowercase();
    assert!(
        described.contains("spends the person's money") && described.contains("approve_dollars"),
        "the money rule is in the description: {described}"
    );
    assert!(generate["inputSchema"]["properties"]["approve_dollars"].is_object());
    assert_eq!(generate["inputSchema"]["additionalProperties"], false);

    // Estimate: free, and it names a price.
    let estimate = c.call(
        "estimate",
        json!({"project": "batteries.topslate", "stand_in": "priced"}),
    );
    assert!(!is_error(&estimate), "{estimate}");
    let price = estimate["structuredContent"]["total"]
        .as_i64()
        .expect("an estimate total");
    assert!(price > 0);

    // Generate without approval: the price comes back as an ordinary answer and nothing is made.
    let media = w.project.join("media");
    let before = files_in(&media);
    let asked = c.call(
        "generate",
        json!({"project": "batteries.topslate", "stand_in": "priced"}),
    );
    assert!(
        !is_error(&asked),
        "asking for approval is an answer, not an error: {asked}"
    );
    assert_eq!(asked["structuredContent"]["status"], "needs_approval");
    assert_eq!(asked["structuredContent"]["estimate"], price);
    assert_eq!(
        files_in(&media),
        before,
        "something was made without approval"
    );

    // An approval above the server's ceiling is refused before anything runs.
    let too_much = c.call(
        "generate",
        json!({"project": "batteries.topslate", "stand_in": "priced", "approve_dollars": 2.0}),
    );
    assert!(is_error(&too_much), "{too_much}");
    assert!(
        text(&too_much).contains("approve_dollars"),
        "{}",
        text(&too_much)
    );
    assert_eq!(files_in(&media), before);

    // Approved: made, and what was spent is what the estimate said.
    let made = c.call(
        "generate",
        json!({"project": "batteries.topslate", "stand_in": "priced", "approve_dollars": 1.0}),
    );
    assert!(!is_error(&made), "{made}");
    assert_eq!(made["structuredContent"]["generate"]["spent"], price);
    assert!(files_in(&media) > before);

    let rendered = c.call(
        "render",
        json!({"project": "batteries.topslate", "presets": ["draft-360"]}),
    );
    assert!(!is_error(&rendered), "{rendered}");
    let report = &rendered["structuredContent"]["renders"][0];
    assert!(
        report["checks"]
            .as_array()
            .unwrap()
            .iter()
            .all(|check| check["passed"] == true),
        "{report}"
    );

    let status = c.call("status", json!({"project": "batteries.topslate"}));
    assert!(!is_error(&status), "{status}");
    assert!(!status["structuredContent"].is_null());
    assert!(w.project.join("renders").read_dir().unwrap().count() >= 1);
}

#[test]
fn paths_outside_the_folder_and_bad_arguments_are_refused_and_run_nothing() {
    let w = work();
    let outside = w.root.parent().unwrap().join("other.topslate");
    let made = studio()
        .arg("new")
        .arg(&outside)
        .arg("--spec")
        .arg(w.root.join("batteries.video.spec.md"))
        .output()
        .unwrap();
    assert!(made.status.success());
    let mut c = Client::start(&w.root, &[]);
    c.initialize();

    for path in [
        "../other.topslate",
        outside.to_str().unwrap(),
        "/etc",
        "",
        "nothing.topslate",
    ] {
        for tool in ["status", "estimate", "generate", "render", "spec_read"] {
            let result = c.call(tool, json!({"project": path}));
            assert!(is_error(&result), "{tool} {path}: {result}");
        }
    }
    // A limit or a key is not an argument.
    let result = c.call(
        "generate",
        json!({"project": "batteries.topslate", "project_cap": "99"}),
    );
    assert!(is_error(&result), "{result}");
    // A tool that does not exist is a protocol error.
    let unknown = c.request(
        "tools/call",
        json!({"name": "delete_project", "arguments": {"project": "batteries.topslate"}}),
    );
    assert!(
        unknown.get("error").is_some() || is_error(&unknown["result"]),
        "{unknown}"
    );
    assert!(w.project.exists() && outside.exists());
}

#[test]
fn the_spec_tools_read_and_write_only_a_valid_spec() {
    let w = work();
    let mut c = Client::start(&w.root, &[]);
    c.initialize();
    let spec_file = w.project.join("video.spec.md");

    let read = c.call("spec_read", json!({"project": "batteries.topslate"}));
    assert!(!is_error(&read), "{read}");
    assert_eq!(
        read["structuredContent"]["spec"],
        fs::read_to_string(&spec_file).unwrap()
    );

    let before = fs::read(&spec_file).unwrap();
    let bad = c.call(
        "spec_write",
        json!({"project": "batteries.topslate", "content": "not a spec"}),
    );
    assert!(is_error(&bad), "{bad}");
    assert_eq!(fs::read(&spec_file).unwrap(), before);

    let edited = SPEC.replacen(
        "Conventional liquid electrolytes",
        "Ordinary liquid electrolytes",
        1,
    );
    let good = c.call(
        "spec_write",
        json!({"project": "batteries.topslate", "content": edited}),
    );
    assert!(!is_error(&good), "{good}");
    assert_eq!(fs::read_to_string(&spec_file).unwrap(), edited);
}

#[test]
fn the_commands_tool_gives_the_same_list_as_the_command() {
    let w = work();
    let mut c = Client::start(&w.root, &[]);
    c.initialize();
    let tool = c.call("commands", json!({}));
    assert!(!is_error(&tool), "{tool}");
    let direct = studio().args(["commands", "--json"]).output().unwrap();
    let direct: Value = serde_json::from_slice(&direct.stdout).unwrap();
    assert_eq!(tool["structuredContent"], direct);
    // The list names the server's own command.
    let names: Vec<&str> = direct["commands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"mcp"));
}

#[test]
fn nothing_but_protocol_messages_goes_to_standard_output_and_a_missing_root_is_refused() {
    let w = work();
    // Every line the server writes while it is asked things is one JSON message (Client::request
    // fails on any other line); and it will not start without a folder that exists.
    let none = studio().arg("mcp").output().unwrap();
    assert!(!none.status.success());
    let missing = studio()
        .arg("mcp")
        .arg("--root")
        .arg(w.root.join("does-not-exist"))
        .output()
        .unwrap();
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("does-not-exist"));
}

fn refused_for_level(result: &Value) -> bool {
    is_error(result) && text(result).contains("level-too-low")
}

#[test]
fn at_level_0_the_server_only_reads_and_says_which_level_would_allow_more() {
    let w = work();
    let mut c = Client::start(&w.root, &["--level", "0"]);
    c.initialize();
    let project = json!({"project": "batteries.topslate"});
    for (tool, given) in [
        ("status", project.clone()),
        ("spec_read", project.clone()),
        (
            "estimate",
            json!({"project": "batteries.topslate", "stand_in": "priced"}),
        ),
    ] {
        let result = c.call(tool, given);
        assert!(!is_error(&result), "{tool}: {result}");
    }
    assert!(!is_error(&c.call("commands", json!({}))));
    let before = fs::read(w.project.join("video.spec.md")).unwrap();
    let write = c.call(
        "spec_write",
        json!({"project": "batteries.topslate", "content": SPEC}),
    );
    assert!(refused_for_level(&write), "{write}");
    assert!(text(&write).contains("level 1"), "{}", text(&write));
    assert_eq!(fs::read(w.project.join("video.spec.md")).unwrap(), before);
    // An estimate that would be remembered is a write.
    let remembered = c.call(
        "estimate",
        json!({"project": "batteries.topslate", "stand_in": "priced", "voice": "Kore"}),
    );
    assert!(refused_for_level(&remembered), "{remembered}");
    for (tool, extra) in [
        ("render", json!({})),
        ("generate", json!({})),
        ("generate", json!({"approve_dollars": 0.5})),
    ] {
        let mut given = json!({"project": "batteries.topslate", "stand_in": "priced"});
        if tool == "render" {
            given = json!({"project": "batteries.topslate"});
        }
        given
            .as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        let result = c.call(tool, given);
        assert!(refused_for_level(&result), "{tool}: {result}");
    }
    assert_eq!(files_in(&w.project.join("media")), 0, "nothing was made");
}

#[test]
fn at_level_1_the_script_can_be_edited_and_nothing_can_be_spent() {
    let w = work();
    let mut c = Client::start(&w.root, &["--level", "1"]);
    c.initialize();
    let edited = SPEC.replacen(
        "Conventional liquid electrolytes",
        "Ordinary liquid electrolytes",
        1,
    );
    let good = c.call(
        "spec_write",
        json!({"project": "batteries.topslate", "content": edited}),
    );
    assert!(!is_error(&good), "{good}");
    assert_eq!(
        fs::read_to_string(w.project.join("video.spec.md")).unwrap(),
        edited
    );
    // Render is allowed to try; it fails for its own reason (nothing is made yet), not the level's.
    let render = c.call(
        "render",
        json!({"project": "batteries.topslate", "presets": ["draft-360"]}),
    );
    assert!(!text(&render).contains("level-too-low"), "{render}");
    // Spending is refused, with and without an approval, and the approval does not matter.
    for approve in [None, Some(0.5)] {
        let mut given = json!({"project": "batteries.topslate", "stand_in": "priced"});
        if let Some(a) = approve {
            given["approve_dollars"] = json!(a);
        }
        let result = c.call("generate", given);
        assert!(refused_for_level(&result), "{result}");
        assert!(text(&result).contains("level 2"), "{}", text(&result));
    }
    assert_eq!(files_in(&w.project.join("media")), 0);
}

#[test]
fn the_level_option_takes_0_to_2_and_its_help_uses_the_words_of_the_data_file() {
    let none = studio()
        .args(["mcp", "--root", "/tmp", "--level", "3"])
        .output()
        .unwrap();
    assert_eq!(none.status.code(), Some(2));
    let bad = studio()
        .args(["mcp", "--root", "/tmp", "--level", "high"])
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(2));
    let help = studio().args(["mcp", "--help"]).output().unwrap();
    let help = String::from_utf8_lossy(&help.stdout).to_string();
    let levels = topslate_data::load().unwrap().policy;
    for level in &levels.levels[..3] {
        assert!(
            help.contains(&format!("{} {}", level.number, level.name)),
            "{help}"
        );
    }
    assert!(
        !help.contains("3 publish"),
        "no tool publishes, so level 3 is not offered: {help}"
    );
}

#[test]
fn every_tool_says_what_it_does_in_the_words_made_from_its_declaration() {
    let w = work();
    let mut c = Client::start(&w.root, &[]);
    c.initialize();
    let listed = c.request("tools/list", json!({}));
    for tool in listed["result"]["tools"].as_array().unwrap() {
        let name = tool["name"].as_str().unwrap();
        let known = topslate_mcp::Tool::from_name(name).unwrap();
        let said =
            topslate_policy::describe_effects(&known.effects(&topslate_mcp::ToolArgs::default()));
        let description = tool["description"].as_str().unwrap();
        assert!(
            description.ends_with(&format!("Effects: {said}")),
            "{name}: {description}"
        );
    }
    let generate = listed["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "generate")
        .unwrap();
    assert!(
        generate["description"]
            .as_str()
            .unwrap()
            .contains("SPENDS MONEY")
    );
}
