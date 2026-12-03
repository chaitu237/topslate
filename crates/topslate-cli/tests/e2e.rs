//! The command-line tool, run as a person would run it, with stand-in
//! providers so nothing is spent.

use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use assert_cmd::Command;
use serde_json::Value;
use topslate_media::Ffmpeg;
use topslate_secrets::Redactor;

const SPEC: &str = include_str!("../../topslate-spec/tests/fixtures/prototype.video.spec.md");
const DRAFTS: [&str; 4] = ["--preset", "draft-360", "--preset", "draft-360-vertical"];

fn helper_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/ffmpeg/out/bin")
}

/// A sidecars folder of this test run's own. `topslate doctor` starts each sidecar, and starting the
/// Indic voice writes its script there, never into the person's `~/Library/Application Support/...`.
fn own_sidecars() -> &'static std::path::Path {
    static DIR: std::sync::OnceLock<tempfile::TempDir> = std::sync::OnceLock::new();
    DIR.get_or_init(|| tempfile::tempdir().unwrap()).path()
}

fn studio() -> Command {
    let mut command = assert_cmd::cargo::cargo_bin_cmd!("topslate");
    command
        .env("TOPSLATE_FFMPEG_DIR", helper_dir())
        .env("TOPSLATE_SIDECARS_DIR", own_sidecars())
        .env("TOPSLATE_KEYCHAIN", "off")
        .timeout(Duration::from_secs(300));
    command
}

struct Work {
    _tmp: tempfile::TempDir,
    spec: PathBuf,
    project: PathBuf,
}

fn work_with(spec_text: &str) -> Work {
    let tmp = tempfile::tempdir().unwrap();
    let spec = tmp.path().join("batteries.video.spec.md");
    fs::write(&spec, spec_text).unwrap();
    let project = tmp.path().join("batteries.topslate");
    Work {
        _tmp: tmp,
        spec,
        project,
    }
}

fn work() -> Work {
    work_with(SPEC)
}

fn json(output: &std::process::Output) -> Value {
    serde_json::from_slice(&output.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout is not one JSON value ({e}): {}",
            String::from_utf8_lossy(&output.stdout)
        )
    })
}

fn run_json(args: &[&str]) -> (std::process::Output, Value) {
    let output = studio().args(args).output().unwrap();
    let value = json(&output);
    (output, value)
}

#[test]
fn one_command_turns_a_spec_into_two_videos() {
    let w = work();
    let spec = w.spec.to_str().unwrap();
    let mut args = vec!["run", spec, "--stand-in", "--json"];
    args.extend(DRAFTS);
    let (output, value) = run_json(&args);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        w.project.is_dir(),
        "the project is made beside the spec file"
    );

    let renders = value["renders"].as_array().unwrap();
    assert_eq!(renders.len(), 2);
    let ffmpeg = Ffmpeg::at(&helper_dir(), Default::default()).unwrap();
    let sizes = [(640, 360), (360, 640)];
    for (render, (width, height)) in renders.iter().zip(sizes) {
        assert_eq!(render["passed"], true, "{render}");
        let video = Path::new(render["video"].as_str().unwrap());
        let probe = ffmpeg.probe(video).unwrap();
        assert_eq!((probe.width, probe.height), (Some(width), Some(height)));
        let reported = render["duration"].as_i64().unwrap();
        let actual = probe.duration.unwrap().0;
        assert!(
            (reported - actual).abs() <= 705_600_000 / 24,
            "{reported} vs {actual}"
        );
        assert!(video.with_extension("srt").is_file() && video.with_extension("vtt").is_file());
    }
    assert!(value["generate"]["made"].as_u64().unwrap() > 0);
    assert_eq!(value["estimate"]["total"], 0);
}

/// Four different pictures, made the way a creator might have them, named by place.
fn own_pictures_folder(dir: &Path) -> Vec<Vec<u8>> {
    use topslate_providers::{ImageRequest, ImageSize};
    let ffmpeg = Ffmpeg::at(&helper_dir(), Default::default()).unwrap();
    let providers = topslate_providers::fake::providers(&ffmpeg);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    fs::create_dir_all(dir).unwrap();
    (1..=4)
        .map(|n| {
            let request = ImageRequest {
                prompt: format!("my own picture number {n}"),
                aspect: topslate_core::Aspect::Landscape,
                size: ImageSize::K1,
                prompt_version: "own".into(),
            };
            let file = dir.join(format!("{n}.png"));
            runtime
                .block_on(providers.image.run(&request, &file))
                .unwrap();
            fs::read(file).unwrap()
        })
        .collect()
}

fn every_file_under(dir: &Path, found: &mut Vec<Vec<u8>>) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            every_file_under(&path, found);
        } else if let Ok(bytes) = fs::read(&path) {
            found.push(bytes);
        }
    }
}

#[test]
fn the_same_spec_completes_with_the_creators_own_pictures_and_uses_them() {
    let w = work();
    let spec = w.spec.to_str().unwrap();
    let folder = w.spec.parent().unwrap().join("my-pictures");
    let pictures = own_pictures_folder(&folder);
    let mut args = vec!["run", spec, "--stand-in", "--pictures"];
    args.push(folder.to_str().unwrap());
    args.push("--json");
    args.extend(&DRAFTS[..2]);
    let (output, value) = run_json(&args);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(value["renders"][0]["passed"], true, "{value}");
    // Each of the creator's pictures is in the project, byte for byte.
    let mut stored = Vec::new();
    every_file_under(&w.project, &mut stored);
    for (n, bytes) in pictures.iter().enumerate() {
        assert!(
            stored.contains(bytes),
            "picture {} is in the project",
            n + 1
        );
    }
    // A folder that does not fit the script stops the command before anything is made.
    fs::remove_file(folder.join("3.png")).unwrap();
    let other = work();
    let refused = studio()
        .args([
            "run",
            other.spec.to_str().unwrap(),
            "--stand-in",
            "--pictures",
        ])
        .arg(&folder)
        .output()
        .unwrap();
    assert!(!refused.status.success());
    let message = String::from_utf8_lossy(&refused.stderr);
    assert!(
        message.contains("scene_03") && message.contains("no picture"),
        "{message}"
    );
}

#[test]
fn running_it_again_reuses_everything() {
    let w = work();
    let spec = w.spec.to_str().unwrap();
    let mut args = vec!["run", spec, "--stand-in", "--json"];
    args.extend(DRAFTS);
    let (first, _) = run_json(&args);
    assert!(first.status.success());
    let (second, value) = run_json(&args);
    assert!(
        second.status.success(),
        "{}",
        String::from_utf8_lossy(&second.stderr)
    );
    assert_eq!(value["generate"]["made"], 0);
    assert!(value["generate"]["reused"].as_u64().unwrap() >= 12);
    assert_eq!(value["generate"]["spent"], 0);
}

#[test]
fn without_approval_a_paid_run_stops_with_code_3_and_spends_nothing() {
    let w = work();
    let spec = w.spec.to_str().unwrap();
    let output = studio()
        .args(["run", spec, "--stand-in=priced", "--json"])
        .args(DRAFTS)
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(3),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("--approve") && stderr.contains('$'),
        "{stderr}"
    );
    assert_eq!(json(&output)["error"]["code"], "needs_approval");

    let (status, value) = run_json(&["status", w.project.to_str().unwrap(), "--json"]);
    assert!(status.status.success());
    assert_eq!(value["spent"], 0);
    assert!(value["jobs"].as_array().unwrap().is_empty());

    // With approval it goes ahead (the stand-ins still make nothing real).
    let approved = studio()
        .args([
            "run",
            spec,
            "--stand-in=priced",
            "--approve",
            "1.00",
            "--json",
        ])
        .args(DRAFTS)
        .output()
        .unwrap();
    assert!(
        approved.status.success(),
        "{}",
        String::from_utf8_lossy(&approved.stderr)
    );
    assert!(json(&approved)["generate"]["spent"].as_i64().unwrap() > 0);

    // Approving less than the estimate is the same as not approving.
    let w2 = work();
    let small = studio()
        .args([
            "run",
            w2.spec.to_str().unwrap(),
            "--stand-in=priced",
            "--approve",
            "0.10",
            "--json",
        ])
        .args(DRAFTS)
        .output()
        .unwrap();
    assert_eq!(small.status.code(), Some(3));
}

#[test]
fn a_broken_spec_is_code_2_with_the_line_at_fault() {
    let w = work_with(&SPEC.replace("schedule:", "schedule: ["));
    let output = studio()
        .args(["run", w.spec.to_str().unwrap(), "--stand-in"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("line"), "{stderr}");
    assert!(
        !w.project.exists(),
        "nothing is made from a spec that does not parse"
    );

    let missing = studio()
        .args(["run", "/no/such/place.video.spec.md", "--stand-in"])
        .output()
        .unwrap();
    assert_eq!(missing.status.code(), Some(2));
    let bad_preset = studio()
        .args([
            "render",
            w.project.to_str().unwrap(),
            "--preset",
            "no-such-preset",
        ])
        .output()
        .unwrap();
    assert_eq!(bad_preset.status.code(), Some(2));
    let usage = studio().args(["generate"]).output().unwrap();
    assert_eq!(usage.status.code(), Some(2));
}

#[test]
fn the_if_unavailable_option_takes_three_words_and_changes_nothing_when_everything_is_offered() {
    let w = work();
    let project = w.project.to_str().unwrap();
    let made = studio()
        .args(["new", project, "--spec", w.spec.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(made.status.success());
    let (_, plain) = run_json(&["estimate", project, "--stand-in=priced", "--json"]);
    for word in ["stop", "upgrade", "downgrade"] {
        let (output, same) = run_json(&[
            "estimate",
            project,
            "--stand-in=priced",
            "--if-unavailable",
            word,
            "--json",
        ]);
        assert!(output.status.success(), "{word}");
        assert_eq!(
            same, plain,
            "{word}: a stand-in offers everything, so nothing is replaced"
        );
    }
    // Any other word is a usage error (code 2) and nothing runs.
    let bad = studio()
        .args([
            "estimate",
            project,
            "--stand-in=priced",
            "--if-unavailable",
            "cheapest",
        ])
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&bad.stderr).contains("upgrade"));
}

#[test]
fn new_status_and_estimate_work_on_their_own() {
    let w = work();
    let project = w.project.to_str().unwrap();
    let made = studio()
        .args(["new", project, "--spec", w.spec.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    let again = studio()
        .args(["new", project, "--spec", w.spec.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(
        again.status.code(),
        Some(1),
        "an existing project is never overwritten"
    );

    let (_, status) = run_json(&["status", project, "--json"]);
    assert_eq!(status["scenes"], 4);
    assert_eq!(status["spent"], 0);
    assert_eq!(status["renders"].as_array().unwrap().len(), 0);
    // A new project has no pictures or voices yet.
    let kinds: Vec<&str> = status["problems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["kind"].as_str().unwrap())
        .collect();
    assert!(
        kinds.contains(&"missing_picture") && kinds.contains(&"missing_voice"),
        "{kinds:?}"
    );

    let (_, estimate) = run_json(&["estimate", project, "--stand-in=priced", "--json"]);
    let lines: Vec<(&str, u64)> = estimate["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| (l["kind"].as_str().unwrap(), l["count"].as_u64().unwrap()))
        .collect();
    assert_eq!(
        lines,
        [("image", 4), ("speech", 4), ("transcribe", 4), ("music", 1)]
    );

    let text = studio().args(["status", project]).output().unwrap();
    let text = String::from_utf8_lossy(&text.stdout);
    assert!(
        text.contains("4 scenes") && text.contains("Why Solid-State"),
        "{text}"
    );
}

#[test]
fn an_interrupt_during_render_leaves_no_partial_file() {
    // Long narration makes the video long enough to interrupt mid-render.
    let long = SPEC.replace(
        "narration: \"",
        &format!("narration: \"{}", "alpha beta gamma delta ".repeat(15)),
    );
    let w = work_with(&long);
    let mut command = std::process::Command::new(assert_cmd::cargo::cargo_bin!("topslate"));
    command
        .args([
            "run",
            w.spec.to_str().unwrap(),
            "--stand-in",
            "--preset",
            "draft-360",
        ])
        .env("TOPSLATE_FFMPEG_DIR", helper_dir())
        .env("TOPSLATE_KEYCHAIN", "off")
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let mut child = command.spawn().unwrap();
    let mut lines = BufReader::new(child.stderr.take().unwrap()).lines();
    loop {
        let line = lines
            .next()
            .expect("the tool ended before rendering")
            .unwrap();
        if line.starts_with("render ") {
            break;
        }
    }
    let pid = child.id().to_string();
    assert!(
        std::process::Command::new("kill")
            .args(["-INT", &pid])
            .status()
            .unwrap()
            .success()
    );
    // Keep draining so the tool never blocks on a full pipe.
    std::thread::spawn(move || lines.for_each(drop));
    let status = child.wait().unwrap();
    assert_eq!(status.code(), Some(130));
    let renders = w.project.join("renders");
    let left: Vec<String> = fs::read_dir(&renders)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn doctor_never_prints_a_key() {
    let output = studio()
        .arg("doctor")
        // Even a key that is shaped like a real one and sits in the environment is never echoed.
        .env(
            "GEMINI_API_KEY",
            "AIzaSyD-not-a-real-key-but-shaped-like-one",
        )
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    assert!(text.contains("key: not set"), "{text}");
    assert!(
        text.contains("media helper: ok")
            && text.contains("fonts: ok")
            && text.contains("data files: ok"),
        "{text}"
    );
    assert_eq!(
        Redactor::default().redact(&text),
        text,
        "no key-shaped text in the output"
    );
    assert!(!text.contains("AIza"));
}

#[test]
fn json_mode_puts_nothing_but_json_on_stdout() {
    let w = work();
    let spec = w.spec.to_str().unwrap();
    let project = w.project.to_str().unwrap();
    for args in [
        vec!["new", project, "--spec", spec, "--json"],
        vec!["status", project, "--json"],
        vec!["estimate", project, "--stand-in", "--json"],
        vec!["doctor", "--json"],
    ] {
        let output = studio().args(&args).output().unwrap();
        assert!(
            output.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        json(&output);
    }
    // Failures are JSON too, with the reason, and the exit code says which kind.
    let output = studio()
        .args(["status", "/no/such/project", "--json"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(json(&output)["error"]["message"].as_str().is_some());
}

#[test]
fn without_a_provider_choice_the_tool_says_what_to_do() {
    let w = work();
    let output = studio()
        .args(["generate", w.project.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("--stand-in"), "{stderr}");
}

#[test]
fn key_set_refuses_piped_input() {
    let output = studio()
        .args(["key", "set", "gemini"])
        .write_stdin("AIzaSyD-not-a-real-key-but-shaped-like-one\n")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("terminal"), "{stderr}");
    assert!(!stderr.contains("AIza"), "the refused text is never echoed");
}

#[test]
fn without_a_key_the_tool_says_how_to_add_one() {
    let w = work();
    let tested = studio().args(["key", "test", "gemini"]).output().unwrap();
    assert_eq!(tested.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&tested.stderr).contains("topslate key set gemini"));

    let made = studio()
        .args([
            "new",
            w.project.to_str().unwrap(),
            "--spec",
            w.spec.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(made.status.success());
    // No --stand-in means the real provider, which needs the key.
    let run = studio()
        .args(["estimate", w.project.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(run.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(
        stderr.contains("topslate key set gemini") && stderr.contains("--stand-in"),
        "{stderr}"
    );

    // Deleting a key that is not there is fine; with the Keychain off there is nothing to touch.
    let deleted = studio().args(["key", "delete", "gemini"]).output().unwrap();
    assert!(
        deleted.status.success(),
        "{}",
        String::from_utf8_lossy(&deleted.stderr)
    );
}

#[test]
fn keys_for_the_other_services_have_their_own_commands_and_say_what_is_missing() {
    // Piped input is refused for every kind, and the refused text is never echoed.
    let piped = studio()
        .args(["key", "set", "anthropic"])
        .write_stdin("sk-ant-not-a-real-key-but-shaped-like-one\n")
        .output()
        .unwrap();
    assert_eq!(piped.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&piped.stderr);
    assert!(
        stderr.contains("terminal") && !stderr.contains("sk-ant"),
        "{stderr}"
    );
    // Without a key stored, the test says how to add one.
    let tested = studio()
        .args(["key", "test", "anthropic"])
        .output()
        .unwrap();
    assert_eq!(tested.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&tested.stderr).contains("topslate key set anthropic"));
    // A paid test exists for Gemini only.
    let spend = studio()
        .args(["key", "test", "anthropic", "--spend"])
        .output()
        .unwrap();
    assert_eq!(spend.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&spend.stderr).contains("Gemini"));
    // A text service is named, and must have a key to store.
    let without = studio()
        .args(["key", "set", "openai-compatible"])
        .output()
        .unwrap();
    assert_eq!(without.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&without.stderr).contains("--profile"));
    let local = studio()
        .args(["key", "delete", "openai-compatible", "--profile", "local"])
        .output()
        .unwrap();
    assert_eq!(local.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&local.stderr).contains("needs no key"));
    // Deleting a key that is not there is fine.
    let deleted = studio()
        .args(["key", "delete", "anthropic"])
        .output()
        .unwrap();
    assert!(
        deleted.status.success(),
        "{}",
        String::from_utf8_lossy(&deleted.stderr)
    );
}

#[test]
fn the_paid_smoke_test_needs_approval_before_it_touches_anything() {
    let output = studio()
        .args(["key", "test", "gemini", "--spend"])
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(3),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("--approve") && stderr.contains('$'),
        "{stderr}"
    );
}

const BRIEF: [&str; 6] = [
    "--title",
    "Solid-state batteries",
    "--topic",
    "solid-state batteries",
    "--thesis",
    "Stack pressure, not chemistry, is the real bottleneck.",
];

#[test]
fn a_brief_becomes_a_script_and_then_two_videos() {
    let w = work();
    let project = w.project.to_str().unwrap();
    let made = studio()
        .args(["new", project])
        .args(BRIEF)
        .arg("--json")
        .output()
        .unwrap();
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    let (_, status) = run_json(&["status", project, "--json"]);
    assert_eq!(
        status["scenes"], 1,
        "a new project holds one placeholder scene"
    );

    let output = studio()
        .args([
            "research",
            project,
            "--stand-in",
            "--scenes",
            "4",
            "--seconds",
            "20",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report = json(&output);
    assert!(report["research"]["scenes_written"].as_u64().unwrap() >= 2);
    assert_eq!(report["research"]["unsourced"], 1);

    let mut args = vec!["run", project, "--stand-in", "--json"];
    args.extend(DRAFTS);
    let (run, value) = run_json(&args);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let renders = value["renders"].as_array().unwrap();
    assert_eq!(renders.len(), 2);
    assert!(renders.iter().all(|r| r["passed"] == true));
}

/// A text server on this computer that answers the two kinds of request research makes, and keeps
/// what it was sent. It speaks just enough HTTP for one request on each connection.
fn fake_text_server() -> (String, std::sync::mpsc::Receiver<String>) {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let (sent, received) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { break };
            let mut raw = Vec::new();
            let mut chunk = [0u8; 4096];
            let (head_end, length) = loop {
                let n = stream.read(&mut chunk).unwrap_or(0);
                if n == 0 {
                    break (0, 0);
                }
                raw.extend_from_slice(&chunk[..n]);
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
                let n = stream.read(&mut chunk).unwrap_or(0);
                if n == 0 {
                    break;
                }
                raw.extend_from_slice(&chunk[..n]);
            }
            let request = String::from_utf8_lossy(&raw).to_string();
            let asks_for_json = request.contains("response_format");
            let content = if asks_for_json {
                serde_json::json!({ "scenes": [
                    { "title": "Why the layers must touch", "narration": "A battery is only as good as the contact between its layers, and pressure is what keeps it.", "camera": "slow-push", "style": "documentary", "seconds": 5 },
                    { "title": "What a dry room does", "narration": "Moisture ruins the cells, so they are built where the air is almost empty of water.", "camera": "slow-push", "style": "documentary", "seconds": 5 },
                    { "title": "Thin separators", "narration": "A separator thinner than a hair keeps the weight down.", "camera": "slow-push", "style": "documentary", "seconds": 5 },
                    { "title": "What comes next", "narration": "The next phone may hold twice the charge in the same space.", "camera": "slow-push", "style": "documentary", "seconds": 5 }
                ]}).to_string()
            } else {
                "- Stack pressure keeps the layers of a solid cell in contact.\n- A dry room keeps moisture out of the cells.\n- Thin separators save weight.".to_string()
            };
            let body = serde_json::json!({
                "id": "x", "object": "chat.completion", "model": "llama3.2",
                "choices": [{ "index": 0, "message": { "role": "assistant", "content": content }, "finish_reason": "stop" }],
                "usage": { "prompt_tokens": 900, "completion_tokens": 400, "total_tokens": 1300 }
            })
            .to_string();
            let reply = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(reply.as_bytes());
            let _ = sent.send(request);
        }
    });
    (format!("http://127.0.0.1:{}/v1/", address.port()), received)
}

#[test]
fn research_and_the_script_can_come_from_a_text_server_of_the_creators_own() {
    let w = work();
    let project = w.project.to_str().unwrap();
    let made = studio()
        .args(["new", project])
        .args(BRIEF)
        .output()
        .unwrap();
    assert!(made.status.success());
    let (url, received) = fake_text_server();
    let output = studio()
        .env("TOPSLATE_TEXT_PROVIDER_URL", &url)
        .args([
            "research",
            project,
            "--stand-in",
            "--text-provider",
            "local",
        ])
        .args(["--scenes", "4", "--seconds", "20", "--json"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report = json(&output);
    assert_eq!(report["research"]["scenes_written"], 4, "{report}");
    // A service like this cannot search, so every statement is unsourced, and the person is told.
    assert_eq!(
        report["research"]["claims"],
        report["research"]["unsourced"]
    );
    assert_eq!(report["research"]["spent"], 0, "a local model is free");
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("no sources"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    // Two requests were made: research (free text) and the script (a schema), neither with a key.
    let first = received.recv_timeout(Duration::from_secs(5)).unwrap();
    let second = received.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(first.starts_with("POST /v1/chat/completions"), "{first}");
    assert!(!first.contains("response_format") && second.contains("response_format"));
    assert!(!first.to_lowercase().contains("authorization:"));
    // The script in the project is the server's, not the stand-in's.
    let spec = fs::read_to_string(w.project.join("video.spec.md")).unwrap();
    assert!(spec.contains("Why the layers must touch"), "{spec}");
    // The script is asked for in the brief's own language (F6: a Hindi brief got an English script
    // when the prompt did not say), and the request says which version of the prompt it is.
    assert!(
        second.contains("in the same language as the title, the topic and the argument"),
        "{second}"
    );
}

#[test]
fn an_unknown_text_provider_or_an_address_that_could_leak_a_key_is_refused_before_anything_runs() {
    let w = work();
    let project = w.project.to_str().unwrap();
    assert!(
        studio()
            .args(["new", project])
            .args(BRIEF)
            .output()
            .unwrap()
            .status
            .success()
    );
    let unknown = studio()
        .args([
            "research",
            project,
            "--stand-in",
            "--text-provider",
            "nowhere",
        ])
        .output()
        .unwrap();
    assert_eq!(unknown.status.code(), Some(2));
    let message = String::from_utf8_lossy(&unknown.stderr);
    assert!(
        message.contains("nowhere") && message.contains("local"),
        "{message}"
    );
    let leaking = studio()
        .env("TOPSLATE_TEXT_PROVIDER_URL", "http://example.com/v1/")
        .args([
            "research",
            project,
            "--stand-in",
            "--text-provider",
            "local",
        ])
        .output()
        .unwrap();
    assert!(!leaking.status.success());
    assert!(String::from_utf8_lossy(&leaking.stderr).contains("https"));
}

#[test]
fn research_stops_for_approval_and_a_brief_needs_enough_words() {
    let w = work();
    let project = w.project.to_str().unwrap();
    assert!(
        studio()
            .args(["new", project])
            .args(BRIEF)
            .output()
            .unwrap()
            .status
            .success()
    );
    let output = studio()
        .args(["research", project, "--stand-in=priced", "--json"])
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(3),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stderr).contains("--approve"));
    let (_, status) = run_json(&["status", project, "--json"]);
    assert_eq!(status["spent"], 0);

    let thin = studio()
        .args([
            "new",
            "/tmp/never-made.topslate",
            "--title",
            "T",
            "--thesis",
            "too short",
        ])
        .output()
        .unwrap();
    assert_eq!(thin.status.code(), Some(2));
    let nothing = studio()
        .args(["new", "/tmp/never-made.topslate"])
        .output()
        .unwrap();
    assert_eq!(nothing.status.code(), Some(2));
    let both = studio()
        .args([
            "new",
            "/tmp/never-made.topslate",
            "--spec",
            w.spec.to_str().unwrap(),
        ])
        .args(BRIEF)
        .output()
        .unwrap();
    assert_eq!(both.status.code(), Some(2));
    assert!(!Path::new("/tmp/never-made.topslate").exists());
}

#[test]
fn an_edited_source_spec_is_not_silently_ignored() {
    let w = work();
    let spec = w.spec.to_str().unwrap();
    let first = studio()
        .args(["run", spec, "--stand-in", "--preset", "draft-360"])
        .output()
        .unwrap();
    assert!(first.status.success());
    assert!(!String::from_utf8_lossy(&first.stderr).contains("already exists"));
    fs::write(
        &w.spec,
        SPEC.replace(
            "Conventional liquid electrolytes",
            "Edited liquid electrolytes",
        ),
    )
    .unwrap();
    let second = studio()
        .args(["run", spec, "--stand-in", "--preset", "draft-360"])
        .output()
        .unwrap();
    assert!(second.status.success());
    let stderr = String::from_utf8_lossy(&second.stderr);
    assert!(
        stderr.contains("already exists") && stderr.contains("video.spec.md"),
        "{stderr}"
    );

    // Editing the project's own spec file is picked up.
    let inner = w.project.join("video.spec.md");
    let text = fs::read_to_string(&inner).unwrap();
    fs::write(
        &inner,
        text.replace(
            "Conventional liquid electrolytes",
            "Hand edited liquid electrolytes",
        ),
    )
    .unwrap();
    let (status, value) = run_json(&["status", w.project.to_str().unwrap(), "--json"]);
    assert!(status.status.success());
    assert_eq!(value["spec"], "changed_on_disk");
    let third = studio()
        .args(["generate", w.project.to_str().unwrap(), "--stand-in"])
        .output()
        .unwrap();
    assert!(
        third.status.success(),
        "{}",
        String::from_utf8_lossy(&third.stderr)
    );
    let (_, value) = run_json(&["status", w.project.to_str().unwrap(), "--json"]);
    assert_eq!(value["spec"], "in_sync");
}

#[test]
fn a_project_remembers_how_it_was_made() {
    let w = work();
    let spec = w.spec.to_str().unwrap();
    let project = w.project.to_str().unwrap();
    let made = |value: &Value| value["generate"]["made"].as_u64().unwrap();

    // Made once with small pictures, no music and estimated timings.
    let mut first = vec![
        "run",
        spec,
        "--stand-in",
        "--json",
        "--image-size",
        "1k",
        "--no-music",
        "--no-transcribe",
    ];
    first.extend(DRAFTS);
    let (output, value) = run_json(&first);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(made(&value) > 0);

    // Run again with no flags at all: the project's own choices are used, so nothing is remade.
    let mut again = vec!["run", project, "--stand-in", "--json"];
    again.extend(DRAFTS);
    let (output, value) = run_json(&again);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        made(&value),
        0,
        "a retry without flags must not change the work"
    );
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(
        said.contains("picture size") && said.contains("1k"),
        "{said}"
    );

    // A flag replaces the remembered choice, and the new choice is remembered in turn.
    let mut bigger = vec!["run", project, "--stand-in", "--json", "--image-size", "2k"];
    bigger.extend(DRAFTS);
    let (_, value) = run_json(&bigger);
    assert_eq!(
        made(&value),
        4,
        "the four pictures are made again at the new size"
    );
    let (_, value) = run_json(&again);
    assert_eq!(made(&value), 0, "2k is now the project's choice");

    // Music can be switched back on.
    let mut music = vec!["run", project, "--stand-in", "--json", "--music"];
    music.extend(DRAFTS);
    let (_, value) = run_json(&music);
    assert_eq!(made(&value), 1, "only the music track is new");
}

#[test]
fn voice_check_choice_is_remembered() {
    let w = work();
    let project = w.project.to_str().unwrap();
    assert!(
        studio()
            .args(["new", project, "--spec", w.spec.to_str().unwrap()])
            .output()
            .unwrap()
            .status
            .success()
    );
    let set = studio()
        .args(["estimate", project, "--stand-in", "--voice-check", "block"])
        .output()
        .unwrap();
    assert!(
        set.status.success(),
        "{}",
        String::from_utf8_lossy(&set.stderr)
    );

    let remembered = studio()
        .args(["estimate", project, "--stand-in"])
        .output()
        .unwrap();
    assert!(remembered.status.success());
    let stderr = String::from_utf8_lossy(&remembered.stderr);
    assert!(stderr.contains("voice check: block"), "{stderr}");

    let reset = studio()
        .args(["estimate", project, "--stand-in", "--voice-check", "warn"])
        .output()
        .unwrap();
    assert!(reset.status.success());

    let after = studio()
        .args(["estimate", project, "--stand-in"])
        .output()
        .unwrap();
    assert!(after.status.success());
    let stderr = String::from_utf8_lossy(&after.stderr);
    assert!(!stderr.contains("voice check"), "{stderr}");
}

/// Every `--flag` that starts an option line of a command's own help text.
fn flags_in_help(help: &str) -> Vec<String> {
    help.lines()
        .filter_map(|line| {
            let line = line.trim_start();
            let line = match line.strip_prefix('-') {
                Some(rest) if !rest.starts_with('-') => rest.split_once(", ")?.1,
                _ => line,
            };
            let flag = line.strip_prefix("--")?;
            let name: String = flag
                .chars()
                .take_while(|c| c.is_ascii_lowercase() || *c == '-')
                .collect();
            (!name.is_empty()).then_some(name)
        })
        .collect()
}

/// The names under the `Commands:` heading of a help text, without `help`.
fn subcommands_in_help(help: &str) -> Vec<String> {
    help.lines()
        .skip_while(|l| !l.starts_with("Commands:"))
        .skip(1)
        .take_while(|l| !l.trim().is_empty())
        .filter_map(|l| l.split_whitespace().next())
        .filter(|name| *name != "help")
        .map(String::from)
        .collect()
}

fn help_of(path: &[String]) -> String {
    let mut command = studio();
    command.args(path).arg("--help");
    let out = command.output().unwrap();
    assert!(out.status.success(), "{path:?} --help failed");
    String::from_utf8(out.stdout).unwrap()
}

fn check_against_help(command: &Value, path: &mut Vec<String>, globals: &[String]) {
    let name = command["name"].as_str().unwrap().to_string();
    path.push(name.clone());
    let help = help_of(path);
    let about = command["about"].as_str().unwrap();
    assert!(!about.is_empty(), "{path:?} has no description");
    let first_words: String = about
        .split_whitespace()
        .take(4)
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        help.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .contains(&first_words),
        "{path:?}: the help does not start like the list says ({first_words})"
    );

    let mut listed = Vec::new();
    for argument in command["arguments"].as_array().unwrap() {
        let id = argument["name"].as_str().unwrap();
        if argument["kind"] == "positional" {
            let shown = argument["value_names"][0].as_str().unwrap();
            assert!(
                help.contains(&format!("<{shown}>")),
                "{path:?}: positional {id} is not in the help"
            );
        } else {
            let long = argument["long"].as_str().unwrap();
            assert!(
                help.contains(&format!("--{long}")),
                "{path:?}: --{long} is not in the help"
            );
            if let Some(short) = argument["short"].as_str() {
                assert!(
                    help.contains(&format!("-{short}, --{long}")),
                    "{path:?}: -{short} is not in the help"
                );
            }
            listed.push(long.to_string());
        }
    }
    for flag in flags_in_help(&help) {
        if flag == "help" || flag == "version" || globals.contains(&flag) {
            continue;
        }
        assert!(
            listed.contains(&flag),
            "{path:?}: --{flag} is in the help but not in the list"
        );
    }

    let children: Vec<String> = command["subcommands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap().to_string())
        .collect();
    let mut in_help = subcommands_in_help(&help);
    let mut in_list = children.clone();
    in_help.sort();
    in_list.sort();
    assert_eq!(in_help, in_list, "{path:?}: subcommands differ");
    for child in command["subcommands"].as_array().unwrap() {
        check_against_help(child, path, globals);
    }
    path.pop();
}

#[test]
fn the_command_list_matches_every_commands_own_help() {
    let out = studio().args(["commands", "--json"]).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let list: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(list["program"], "topslate");

    let globals: Vec<String> = list["global_options"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["long"].as_str().unwrap().to_string())
        .collect();
    assert!(globals.contains(&"json".to_string()));

    // The top-level help names the same commands.
    let top = help_of(&[]);
    let mut shown = subcommands_in_help(&top);
    let mut listed: Vec<String> = list["commands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap().to_string())
        .collect();
    shown.sort();
    listed.sort();
    assert_eq!(shown, listed);
    assert!(
        listed.contains(&"commands".to_string()),
        "the list names itself"
    );

    for command in list["commands"].as_array().unwrap() {
        check_against_help(command, &mut Vec::new(), &globals);
    }
    // Spot checks of what an agent most needs to know.
    let find = |name: &str| {
        list["commands"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"] == name)
            .unwrap()
    };
    let generate = find("generate");
    let approve = generate["arguments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["long"] == "approve")
        .expect("generate lists --approve");
    assert_eq!(approve["takes_value"], true);
    assert_eq!(approve["value_optional"], false);
    let stand_in = generate["arguments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["long"] == "stand-in")
        .unwrap();
    assert_eq!(
        stand_in["value_optional"], true,
        "--stand-in can be given with no value"
    );
    assert_eq!(
        stand_in["possible_values"],
        serde_json::json!(["free", "priced"])
    );
    assert_eq!(approve["required"], false);
    let key = find("key");
    assert_eq!(key["subcommands"].as_array().unwrap().len(), 3);
}

#[test]
fn a_text_model_can_be_chosen_by_name_and_is_priced_as_itself() {
    let w = work();
    let project = w.project.to_str().unwrap().to_string();
    let made = studio()
        .args(["new", &project, "--spec", w.spec.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(made.status.success());
    // Research without an approval stops and names its price, so nothing is spent and nothing is called.
    let price = |model: Option<&str>| -> i64 {
        let mut command = studio();
        command.args(["research", &project, "--stand-in=priced", "--json"]);
        if let Some(model) = model {
            command.args(["--text-model", model]);
        }
        let out = command.output().unwrap();
        assert_eq!(
            out.status.code(),
            Some(3),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        json(&out)["error"]["estimate"]
            .as_i64()
            .expect("an estimate")
    };
    let usual = price(None);
    assert_eq!(
        price(Some("gemini-3.8-flash")),
        usual,
        "naming the usual model changes nothing"
    );
    let argon = price(Some("gemini-4-argon"));
    let lite = price(Some("gemini-3.1-flash-lite"));
    assert!(
        argon > usual && usual > lite,
        "argon {argon}, usual {usual}, lite {lite}"
    );
    // Measured live (2026-11-13): research and the script with hydrogen cost 171,007 millionths of a dollar.
    let hydrogen = price(Some("gemini-4-hydrogen"));
    assert!(
        hydrogen > 171_007,
        "the hydrogen estimate {hydrogen} is below what it really cost"
    );

    // A model the program has no price for is refused, and the answer names the ones it has.
    let unknown = studio()
        .args([
            "research",
            &project,
            "--stand-in=priced",
            "--text-model",
            "gemini-5-helium",
        ])
        .output()
        .unwrap();
    assert_eq!(unknown.status.code(), Some(2));
    let said = String::from_utf8_lossy(&unknown.stderr);
    assert!(
        said.contains("gemini-5-helium") && said.contains("gemini-4-argon"),
        "{said}"
    );
}

#[test]
fn doctor_says_the_provider_list_was_not_checked_when_there_is_no_key() {
    let text = studio().arg("doctor").output().unwrap();
    assert!(text.status.success());
    let said = String::from_utf8_lossy(&text.stdout).into_owned();
    assert!(said.contains("models: not checked"), "{said}");
    let (output, value) = run_json(&["doctor", "--json"]);
    assert!(output.status.success());
    assert_eq!(value["models"]["checked"], false, "{value}");
}

#[test]
fn a_language_the_voice_was_never_tried_with_is_noted_and_the_run_goes_on() {
    let w = work();
    let project = w.project.to_str().unwrap();
    assert!(
        studio()
            .args(["new", project, "--spec", w.spec.to_str().unwrap()])
            .output()
            .unwrap()
            .status
            .success()
    );
    let note = |language: &str| -> String {
        let out = studio()
            .args(["estimate", project, "--stand-in", "--language", language])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stderr).into_owned()
    };
    assert!(
        !note("hi").contains("not been tried"),
        "Hindi has been tried"
    );
    let said = note("ta");
    assert!(
        said.contains("`ta`") && said.contains("en, hi, mr"),
        "{said}"
    );
}
