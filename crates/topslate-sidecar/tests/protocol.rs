//! The sidecar protocol, against the stand-in sidecar (a real separate program) and against small
//! shell programs that each break the protocol in one way.

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use topslate_sidecar::{Kind, Limits, PROTOCOL_VERSION, Sidecar, SidecarError};

const STANDIN: &str = env!("CARGO_BIN_EXE_topslate-standin-sidecar");

fn limits() -> Limits {
    Limits {
        // Generous: the first run of a new program on a Mac can take seconds while the system checks it.
        start: Duration::from_secs(20),
        floor: Duration::from_secs(2),
        slack: 3.0,
        max_answer_bytes: 100_000,
        memory_available_mb: 8_000,
    }
}

fn standin(kind: &str) -> Sidecar {
    Sidecar::start(Path::new(STANDIN), &[kind], limits()).unwrap()
}

/// A shell program as a sidecar. `HELLO` in the script is replaced by a good hello line.
fn script(dir: &Path, body: &str) -> PathBuf {
    let hello = r#"{"ok":true,"name":"fake","protocol":1,"kind":"speech","languages":["hi"],"model":null,"peak_memory_mb":100,"seconds_per_audio_minute":1.0,"cost_micros_per_audio_minute":0}"#;
    let hello_t = hello.replace("\"speech\"", "\"transcribe\"");
    let path = dir.join(format!("fake-{}.sh", fs::read_dir(dir).unwrap().count()));
    let body = body
        .replace("HELLO_T", &format!("read line; echo '{hello_t}'"))
        .replace("HELLO", &format!("read line; echo '{hello}'"));
    fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn start(dir: &Path, body: &str) -> Result<Sidecar, SidecarError> {
    Sidecar::start(&script(dir, body), &[], limits())
}

fn err<T>(result: Result<T, SidecarError>) -> SidecarError {
    match result {
        Err(e) => e,
        Ok(_) => panic!("it was accepted"),
    }
}

/// Whether a process is still there. Waits a little: a process that was killed takes a moment to go.
fn gone(pid: u32) -> bool {
    let until = Instant::now() + Duration::from_secs(3);
    loop {
        let alive = Command::new("kill")
            .args(["-0", &pid.to_string()])
            .output()
            .unwrap()
            .status
            .success();
        if !alive {
            return true;
        }
        if Instant::now() > until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn tmp() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().canonicalize().unwrap();
    (tmp, dir)
}

#[test]
fn the_stand_in_voice_says_hello_passes_a_health_check_and_makes_a_recording() {
    let (_t, dir) = tmp();
    let mut s = standin("speech");
    let hello = s.hello().clone();
    assert_eq!(hello.protocol, PROTOCOL_VERSION);
    assert_eq!(hello.kind, Kind::Speech);
    assert_eq!(hello.cost_micros_per_audio_minute, 0);
    assert!(!hello.name.is_empty() && hello.peak_memory_mb > 0);
    s.health().unwrap();
    let out = dir.join("scene-1.wav");
    let made = s
        .speech(
            "नमस्ते दुनिया यह एक परीक्षण है",
            Some("hi"),
            None,
            &out,
            Duration::from_secs(3),
        )
        .unwrap();
    let bytes = fs::read(&out).unwrap();
    assert_eq!(&bytes[..4], b"RIFF");
    assert!(made.audio_ms >= 1000, "{made:?}");
    // It can be asked again, and then leaves when told to.
    s.speech(
        "two words",
        None,
        Some("Kore"),
        &dir.join("scene-2.wav"),
        Duration::from_secs(1),
    )
    .unwrap();
    let pid = s.pid();
    s.shutdown();
    assert!(gone(pid));
}

#[test]
fn the_stand_in_recogniser_returns_words_in_order_inside_the_recording() {
    let (_t, dir) = tmp();
    let audio = dir.join("a.wav");
    fs::write(&audio, b"RIFF....").unwrap();
    let mut s = standin("transcribe");
    assert_eq!(s.hello().kind, Kind::Transcribe);
    let words = s
        .transcribe(
            &audio,
            Duration::from_millis(2500),
            Some("mr"),
            Some("हे एक वाक्य आहे"),
        )
        .unwrap();
    let said: Vec<&str> = words.iter().map(|w| w.text.as_str()).collect();
    assert_eq!(said, ["हे", "एक", "वाक्य", "आहे"]);
    let mut last = 0;
    for w in &words {
        assert!(
            w.start_ms >= last && w.start_ms <= w.end_ms && w.end_ms <= 2500,
            "{words:?}"
        );
        last = w.start_ms;
    }
    // Without the script it still answers with words that fit.
    let words = s
        .transcribe(&audio, Duration::from_millis(1200), None, None)
        .unwrap();
    assert!(!words.is_empty() && words.iter().all(|w| w.end_ms <= 1200));
}

#[test]
fn a_sidecar_is_only_asked_for_what_it_does() {
    let (_t, dir) = tmp();
    let mut voice = standin("speech");
    let e = err(voice.transcribe(&dir.join("a.wav"), Duration::from_secs(1), None, None));
    assert!(matches!(e, SidecarError::WrongKind { .. }), "{e}");
    // Asking the wrong thing does not end it.
    voice.health().unwrap();
    let mut ears = standin("transcribe");
    let e = err(ears.speech("x", None, None, &dir.join("x.wav"), Duration::from_secs(1)));
    assert!(matches!(e, SidecarError::WrongKind { .. }), "{e}");
}

#[test]
fn a_program_that_is_not_there_or_says_nothing_or_leaves_is_refused_in_words() {
    let (_t, dir) = tmp();
    let e = err(Sidecar::start(&dir.join("no-such-program"), &[], limits()));
    assert!(matches!(e, SidecarError::Start(_)), "{e}");
    let e = err(start(&dir, "exit 0"));
    assert!(matches!(e, SidecarError::Exited), "{e}");
    let e = err(start(
        &dir,
        "read line; echo 'hello, I am not json'; sleep 5",
    ));
    assert!(matches!(e, SidecarError::Protocol(_)), "{e}");
    // JSON, but not a hello: a field is missing, or there is one too many.
    let e = err(start(
        &dir,
        r#"read line; echo '{"ok":true,"name":"x"}'; sleep 5"#,
    ));
    assert!(matches!(e, SidecarError::Protocol(_)), "{e}");
}

#[test]
fn a_sidecar_that_hangs_is_stopped_at_the_time_limit_with_everything_it_started() {
    let (_t, dir) = tmp();
    // Hangs before hello, having started a program of its own.
    let child = dir.join("child.pid");
    let began = Instant::now();
    // Five seconds, not one: a new script can take a moment to start on a Mac, and it must have
    // started its own program before the limit for this test to mean anything.
    let quick = Limits {
        start: Duration::from_secs(5),
        ..limits()
    };
    let hanging = script(
        &dir,
        &format!("sleep 300 & echo $! > '{}'; wait", child.display()),
    );
    let e = err(Sidecar::start(&hanging, &[], quick));
    assert!(
        matches!(e, SidecarError::Timeout { what: "hello", .. }),
        "{e}"
    );
    assert!(
        began.elapsed() < Duration::from_secs(12),
        "{:?}",
        began.elapsed()
    );
    let grandchild: u32 = fs::read_to_string(&child).unwrap().trim().parse().unwrap();
    assert!(
        gone(grandchild),
        "the program the sidecar started is still running"
    );

    // Hangs on a request.
    let mut s = start(&dir, "HELLO; read line; sleep 300").unwrap();
    let pid = s.pid();
    let began = Instant::now();
    let e = err(s.speech("x", None, None, &dir.join("x.wav"), Duration::from_secs(1)));
    assert!(
        matches!(e, SidecarError::Timeout { what: "speech", .. }),
        "{e}"
    );
    // floor 2 s + 1 s of audio at 1 s a minute, times 3: a little over 2 s.
    assert!(
        began.elapsed() < Duration::from_secs(6),
        "{:?}",
        began.elapsed()
    );
    assert!(gone(pid));
    // Once stopped it stays stopped.
    assert!(s.health().is_err());
}

#[test]
fn another_protocol_version_or_too_much_memory_is_refused_before_any_work() {
    let (_t, dir) = tmp();
    let hello = |change: &str| {
        let base = r#"{"ok":true,"name":"fake","protocol":1,"kind":"speech","languages":[],"model":null,"peak_memory_mb":100,"seconds_per_audio_minute":1.0,"cost_micros_per_audio_minute":0}"#;
        let (from, to) = change.split_once("=>").unwrap();
        assert!(base.contains(from));
        format!("read line; echo '{}'; sleep 300", base.replace(from, to))
    };
    let e = err(start(&dir, &hello(r#""protocol":1=>"protocol":2"#)));
    assert_eq!(e, SidecarError::Version { theirs: 2, ours: 1 });
    let e = err(start(
        &dir,
        &hello(r#""peak_memory_mb":100=>"peak_memory_mb":9000"#),
    ));
    assert_eq!(
        e,
        SidecarError::TooMuchMemory {
            declared_mb: 9000,
            available_mb: 8000
        }
    );
    // A speed that is not a speed, a cost below nothing, a name with a path in it.
    for bad in [
        r#""seconds_per_audio_minute":1.0=>"seconds_per_audio_minute":0"#,
        r#""seconds_per_audio_minute":1.0=>"seconds_per_audio_minute":-3"#,
        r#""cost_micros_per_audio_minute":0=>"cost_micros_per_audio_minute":-1"#,
        r#""name":"fake"=>"name":"../../fake""#,
        r#""name":"fake"=>"name":"""#,
        r#""ok":true=>"ok":false,"error":"no model""#,
    ] {
        let e = err(start(&dir, &hello(bad)));
        assert!(
            matches!(e, SidecarError::Protocol(_) | SidecarError::Refused(_)),
            "{bad}: {e}"
        );
    }
}

#[test]
fn an_answer_that_is_too_long_ends_the_sidecar() {
    let (_t, dir) = tmp();
    let mut s = start(
        &dir,
        "HELLO; read line; i=0; while [ $i -lt 30000 ]; do printf 'aaaaaaaaaa'; i=$((i+1)); done; echo; sleep 300",
    )
    .unwrap();
    let pid = s.pid();
    let e = err(s.health());
    assert_eq!(e, SidecarError::TooLong { limit: 100_000 });
    assert!(gone(pid));
}

#[test]
fn a_recording_must_be_a_real_file_at_the_place_that_was_asked_for() {
    let (_t, dir) = tmp();
    let out = dir.join("out.wav");
    let elsewhere = dir.join("elsewhere.wav");
    fs::write(&elsewhere, b"RIFF").unwrap();
    let answer = |json: &str, before: &str| {
        let mut s = start(
            &dir,
            &format!("HELLO; read line; {before} echo '{json}'; sleep 300"),
        )
        .unwrap();
        let pid = s.pid();
        let e = err(s.speech("x", None, None, &out, Duration::from_secs(1)));
        assert!(
            gone(pid),
            "a sidecar that made the wrong thing was left running"
        );
        let _ = fs::remove_file(&out);
        e
    };
    // It wrote the file, and says it wrote somewhere else.
    let e = answer(
        &format!(
            r#"{{"ok":true,"out":"{}","audio_ms":500}}"#,
            elsewhere.display()
        ),
        &format!("echo RIFF > '{}';", out.display()),
    );
    assert!(matches!(e, SidecarError::Output(_)), "{e}");
    // It says it wrote the file and did not.
    let good = format!(r#"{{"ok":true,"out":"{}","audio_ms":500}}"#, out.display());
    let e = answer(&good, "");
    assert!(matches!(e, SidecarError::Output(_)), "{e}");
    // It left a link there instead of a file.
    let e = answer(
        &good,
        &format!("ln -s '{}' '{}';", elsewhere.display(), out.display()),
    );
    assert!(matches!(e, SidecarError::Output(_)), "{e}");
    // An empty file, or a length of nothing.
    let e = answer(&good, &format!(": > '{}';", out.display()));
    assert!(matches!(e, SidecarError::Output(_)), "{e}");
    let e = answer(
        &format!(r#"{{"ok":true,"out":"{}","audio_ms":0}}"#, out.display()),
        &format!("echo RIFF > '{}';", out.display()),
    );
    assert!(matches!(e, SidecarError::Output(_)), "{e}");

    // The place asked for must be new and absolute: nothing is asked of the sidecar otherwise.
    let mut s = standin("speech");
    symlink(&elsewhere, &out).unwrap();
    let e = err(s.speech("x", None, None, &out, Duration::from_secs(1)));
    assert!(matches!(e, SidecarError::Output(_)), "{e}");
    let e = err(s.speech(
        "x",
        None,
        None,
        Path::new("relative.wav"),
        Duration::from_secs(1),
    ));
    assert!(matches!(e, SidecarError::Output(_)), "{e}");
    assert_eq!(
        fs::read(&elsewhere).unwrap(),
        b"RIFF",
        "the link was written through"
    );
}

#[test]
fn word_timings_that_cannot_be_true_are_refused() {
    let (_t, dir) = tmp();
    let audio = dir.join("a.wav");
    fs::write(&audio, b"RIFF").unwrap();
    for words in [
        // Out of order, ends before it starts, past the end of the recording, no text, a field too many.
        r#"[{"text":"a","start_ms":500,"end_ms":600},{"text":"b","start_ms":100,"end_ms":200}]"#,
        r#"[{"text":"a","start_ms":500,"end_ms":400}]"#,
        r#"[{"text":"a","start_ms":900,"end_ms":1500}]"#,
        r#"[{"text":"","start_ms":0,"end_ms":100}]"#,
        r#"[{"text":"a","start_ms":0,"end_ms":100,"run":"rm -rf"}]"#,
        r#"[{"text":"a","start_ms":-5,"end_ms":100}]"#,
        r#""not a list""#,
    ] {
        let mut s = start(
            &dir,
            &format!(r#"HELLO_T; read line; echo '{{"ok":true,"words":{words}}}'; sleep 300"#),
        )
        .unwrap();
        let pid = s.pid();
        let e = err(s.transcribe(&audio, Duration::from_millis(1000), None, None));
        assert!(matches!(e, SidecarError::Protocol(_)), "{words}: {e}");
        assert!(gone(pid));
    }
}

#[test]
fn a_sidecar_that_says_it_cannot_is_believed_and_can_be_asked_again() {
    let (_t, dir) = tmp();
    let mut s = start(
        &dir,
        r#"HELLO; read line; echo '{"ok":false,"error":"the model file is missing: install hi-voice.onnx"}'; read line; echo '{"ok":true}'; sleep 300"#,
    )
    .unwrap();
    let e = err(s.speech("x", None, None, &dir.join("x.wav"), Duration::from_secs(1)));
    assert_eq!(
        e,
        SidecarError::Refused("the model file is missing: install hi-voice.onnx".into())
    );
    s.health().unwrap();
}

#[test]
fn a_sidecar_that_is_dropped_is_not_left_running() {
    let (_t, dir) = tmp();
    let s = start(&dir, "HELLO; sleep 300").unwrap();
    let pid = s.pid();
    drop(s);
    assert!(gone(pid));
    let s = standin("speech");
    let pid = s.pid();
    drop(s);
    assert!(gone(pid));
}

#[test]
fn what_is_sent_is_one_json_object_a_line_and_text_cannot_break_out_of_it() {
    let (_t, dir) = tmp();
    let seen = dir.join("seen.txt");
    let mut s = start(
        &dir,
        &format!(
            r#"HELLO; read -r line; printf '%s\n' "$line" > '{}'; echo '{{"ok":false,"error":"seen"}}'; sleep 300"#,
            seen.display()
        ),
    )
    .unwrap();
    let hostile = "line one\n{\"op\":\"shutdown\"}\n\"quoted\" \\ back";
    let _ = s.speech(
        hostile,
        Some("hi"),
        Some("v"),
        &dir.join("x.wav"),
        Duration::from_secs(1),
    );
    let sent = fs::read_to_string(&seen).unwrap();
    let value: serde_json::Value = serde_json::from_str(sent.trim()).unwrap();
    assert_eq!(value["op"], "speech");
    assert_eq!(value["text"], hostile);
    assert_eq!(value["language"], "hi");
    assert_eq!(value["out"], dir.join("x.wav").to_str().unwrap());
}
