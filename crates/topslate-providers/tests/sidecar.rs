//! A sidecar as TopSlate's voice and recogniser, against small shell programs that speak the
//! protocol. (The stand-in sidecar itself is tested in `topslate-sidecar` and, end to end, in the
//! command-line crate.)

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use topslate_core::{Flicks, Micros};
use topslate_providers::sidecar::{SidecarConfig, SidecarSpeech, SidecarTranscriber, check};
use topslate_providers::{
    ProviderError, SpeechRequest, SpeechSynthesizer, TranscribeRequest, Transcriber,
};
use topslate_sidecar::{Kind, Limits};

const HELLO: &str = r#"{"ok":true,"name":"fake","protocol":1,"kind":"KIND","languages":[],"model":null,"peak_memory_mb":100,"seconds_per_audio_minute":1.0,"cost_micros_per_audio_minute":0}"#;

/// A voice: answers each speech request by writing a file where it is told to. It notes every start
/// in `starts`, and leaves after `lives` requests (0: never).
fn voice(dir: &Path, hello: &str, lives: u32) -> PathBuf {
    let path = dir.join("voice.sh");
    let script = format!(
        r#"#!/bin/sh
echo started >> '{starts}'
read -r line; echo '{hello}'
n=0
while read -r line; do
  case "$line" in *'"op":"health"'*) echo '{{"ok":true}}'; continue;; *'"op":"shutdown"'*) exit 0;; esac
  out=$(printf '%s' "$line" | sed 's/.*"out":"\([^"]*\)".*/\1/')
  printf 'RIFFfake' > "$out"
  printf '{{"ok":true,"out":"%s","audio_ms":1200}}\n' "$out"
  n=$((n+1))
  if [ {lives} -gt 0 ] && [ $n -ge {lives} ]; then exit 0; fi
done
"#,
        starts = dir.join("starts").display(),
        hello = hello.replace("KIND", "speech"),
    );
    fs::write(&path, script).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn program(dir: &Path, name: &str, body: &str) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn config(program: PathBuf) -> SidecarConfig {
    SidecarConfig {
        name: "hindi-voice".into(),
        program,
        args: Vec::new(),
        limits: Limits {
            start: Duration::from_secs(20),
            floor: Duration::from_secs(5),
            slack: 3.0,
            max_answer_bytes: 100_000,
            memory_available_mb: 8_000,
        },
        seconds_per_audio_minute: 30.0,
        install: "Install the hindi voice from example.org.".into(),
        known_models: Vec::new(),
        allow_unlisted_model: false,
    }
}

fn say(text: &str) -> SpeechRequest {
    SpeechRequest {
        text: text.into(),
        voice: "Kore".into(),
        language: Some("hi".into()),
        prompt_version: "v1".into(),
    }
}

fn starts(dir: &Path) -> usize {
    fs::read_to_string(dir.join("starts")).map_or(0, |t| t.lines().count())
}

fn tmp() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().canonicalize().unwrap();
    (tmp, dir)
}

#[tokio::test]
async fn a_sidecar_voice_makes_the_recording_for_nothing_and_is_started_once() {
    let (_t, dir) = tmp();
    let speech = SidecarSpeech::new(config(voice(&dir, HELLO, 0)));
    // Free in the estimate, with the time from what the sidecar's entry declares.
    let estimate = speech.estimate(&say("one two three four five six"));
    assert_eq!(estimate.cost, Micros::ZERO);
    assert!(estimate.seconds >= 1, "{estimate:?}");

    let out = dir.join("scene-1.wav");
    let record = speech.run(&say("नमस्ते दुनिया"), &out).await.unwrap();
    assert_eq!(fs::read(&out).unwrap(), b"RIFFfake");
    assert_eq!(record.cost, Micros::ZERO);
    assert_eq!(record.provider, "sidecar");
    assert_eq!(record.model, "hindi-voice");
    assert_eq!(record.prompt_version, "v1");
    // Nothing else is left beside the recording.
    let left: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.contains("scene-1") && n != "scene-1.wav")
        .collect();
    assert!(left.is_empty(), "{left:?}");

    // A recording that is already there is replaced, and the same sidecar is used again.
    speech.run(&say("again"), &out).await.unwrap();
    speech
        .run(&say("more"), &dir.join("scene-2.wav"))
        .await
        .unwrap();
    assert_eq!(starts(&dir), 1);
}

#[tokio::test]
async fn a_sidecar_that_is_not_installed_says_what_to_install_and_makes_nothing() {
    let (_t, dir) = tmp();
    let speech = SidecarSpeech::new(config(dir.join("not-installed")));
    let out = dir.join("scene-1.wav");
    let error = speech.run(&say("x"), &out).await.unwrap_err();
    let text = error.to_string();
    assert!(matches!(error, ProviderError::Unsupported(_)), "{text}");
    assert!(
        text.contains("hindi-voice") && text.contains("Install the hindi voice"),
        "{text}"
    );
    assert!(!error.retryable());
    assert!(!out.exists());
}

#[tokio::test]
async fn a_sidecar_of_the_wrong_kind_or_one_that_charges_is_refused() {
    let (_t, dir) = tmp();
    // A recogniser where a voice was asked for.
    let wrong = program(
        &dir,
        "wrong.sh",
        &format!(
            "read -r line; echo '{}'; sleep 300",
            HELLO.replace("KIND", "transcribe")
        ),
    );
    let error = SidecarSpeech::new(config(wrong))
        .run(&say("x"), &dir.join("a.wav"))
        .await
        .unwrap_err();
    assert!(error.to_string().contains("transcribe"), "{error}");
    // A sidecar with a price: an estimate of nothing would then be untrue.
    let paid = voice(
        &dir,
        &HELLO.replace(
            "\"cost_micros_per_audio_minute\":0",
            "\"cost_micros_per_audio_minute\":5000",
        ),
        0,
    );
    let error = SidecarSpeech::new(config(paid))
        .run(&say("x"), &dir.join("b.wav"))
        .await
        .unwrap_err();
    assert!(error.to_string().contains("price"), "{error}");
    assert!(!dir.join("b.wav").exists());
}

#[tokio::test]
async fn what_a_sidecar_says_it_cannot_do_is_passed_on_and_not_tried_again() {
    let (_t, dir) = tmp();
    let refusing = program(
        &dir,
        "refusing.sh",
        &format!(
            r#"read -r line; echo '{}'; while read -r line; do echo '{{"ok":false,"error":"this voice cannot say Marathi"}}'; done"#,
            HELLO.replace("KIND", "speech")
        ),
    );
    let error = SidecarSpeech::new(config(refusing))
        .run(&say("x"), &dir.join("a.wav"))
        .await
        .unwrap_err();
    assert!(matches!(error, ProviderError::Rejected(_)), "{error}");
    assert!(
        error.to_string().contains("this voice cannot say Marathi"),
        "{error}"
    );
    assert!(!error.retryable());
}

#[tokio::test]
async fn a_recording_that_was_begun_and_then_refused_is_not_left_behind() {
    let (_t, dir) = tmp();
    // Writes the file where it is told to, and then says it could not.
    let half = program(
        &dir,
        "half.sh",
        &format!(
            r#"read -r line; echo '{}'; while read -r line; do out=$(printf '%s' "$line" | sed 's/.*"out":"\([^"]*\)".*/\1/'); printf 'RIFFhalf' > "$out"; echo '{{"ok":false,"error":"ran out of memory half way"}}'; done"#,
            HELLO.replace("KIND", "speech")
        ),
    );
    let out = dir.join("scene-1.wav");
    let error = SidecarSpeech::new(config(half))
        .run(&say("x"), &out)
        .await
        .unwrap_err();
    assert!(error.to_string().contains("half way"), "{error}");
    let left: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.contains("scene-1"))
        .collect();
    assert!(left.is_empty(), "{left:?}");
}

#[tokio::test]
async fn a_sidecar_that_stopped_is_started_again_for_the_next_call() {
    let (_t, dir) = tmp();
    // Leaves after each request it answers.
    let speech = SidecarSpeech::new(config(voice(&dir, HELLO, 1)));
    speech.run(&say("one"), &dir.join("1.wav")).await.unwrap();
    speech.run(&say("two"), &dir.join("2.wav")).await.unwrap();
    assert!(dir.join("2.wav").exists());
    assert_eq!(starts(&dir), 2);
}

#[tokio::test]
async fn a_sidecar_recogniser_returns_the_words_with_their_times() {
    let (_t, dir) = tmp();
    let ears = program(
        &dir,
        "ears.sh",
        &format!(
            r#"read -r line; echo '{}'; while read -r line; do echo '{{"ok":true,"words":[{{"text":"नमस्ते","start_ms":0,"end_ms":600}},{{"text":"दुनिया","start_ms":600,"end_ms":1500}}]}}'; done"#,
            HELLO.replace("KIND", "transcribe")
        ),
    );
    let transcriber = SidecarTranscriber::new(config(ears));
    let request = TranscribeRequest {
        audio: dir.join("a.wav"),
        length: Flicks::from_millis(2000),
        language: Some("hi".into()),
    };
    assert_eq!(transcriber.estimate(&request).cost, Micros::ZERO);
    let (words, record) = transcriber.run(&request).await.unwrap();
    assert_eq!(words.len(), 2);
    assert_eq!(words[0].word, "नमस्ते");
    assert_eq!(words[1].start, Flicks::from_millis(600));
    assert_eq!(words[1].end, Flicks::from_millis(1500));
    assert_eq!(
        (record.cost, record.provider.as_str()),
        (Micros::ZERO, "sidecar")
    );
}

#[test]
fn a_check_starts_the_sidecar_says_what_it_is_and_leaves_nothing_running() {
    let (_t, dir) = tmp();
    let said = check(&config(voice(&dir, HELLO, 0)), Kind::Speech).unwrap();
    assert!(said.contains("fake"), "{said}");
    assert!(check(&config(voice(&dir, HELLO, 0)), Kind::Transcribe).is_err());
    let error = check(&config(dir.join("missing")), Kind::Speech).unwrap_err();
    assert!(
        error.to_string().contains("Install the hindi voice"),
        "{error}"
    );
}

const MODEL: &str = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";

fn hello_with_model() -> String {
    HELLO.replace(
        "\"model\":null",
        &format!(
            "\"model\":{{\"file\":\"hi-voice.onnx\",\"sha256\":\"{}\"}}",
            MODEL.to_uppercase()
        ),
    )
}

#[tokio::test]
async fn a_sidecar_whose_model_is_not_in_the_registry_is_refused_unless_the_person_allows_it() {
    let (_t, dir) = tmp();
    let program = voice(&dir, &hello_with_model(), 0);
    let out = dir.join("scene-1.wav");

    // Not in the registry: nothing is made, and the message says how to check the file.
    let error = SidecarSpeech::new(config(program.clone()))
        .run(&say("x"), &out)
        .await
        .unwrap_err();
    let said = error.to_string();
    assert!(matches!(error, ProviderError::Unsupported(_)), "{said}");
    assert!(
        said.contains("hi-voice.onnx") && said.contains("registry"),
        "{said}"
    );
    assert!(
        said.contains("topslate models check") && said.contains("--allow-unlisted-model"),
        "{said}"
    );
    assert!(!out.exists());

    // In the registry (whatever the letter case of the hash): used.
    let mut listed = config(program.clone());
    listed.known_models = vec!["0".repeat(64), MODEL.to_string()];
    SidecarSpeech::new(listed)
        .run(&say("x"), &out)
        .await
        .unwrap();
    assert!(out.exists());

    // Not in the registry, and the person said to use it anyway.
    let mut allowed = config(program);
    allowed.allow_unlisted_model = true;
    SidecarSpeech::new(allowed)
        .run(&say("x"), &dir.join("scene-2.wav"))
        .await
        .unwrap();
}

#[tokio::test]
async fn a_sidecar_can_be_started_before_anything_is_made_and_is_then_kept() {
    let (_t, dir) = tmp();
    // One that cannot be used says so at once.
    let unlisted = SidecarSpeech::new(config(voice(&dir, &hello_with_model(), 0)));
    assert!(
        unlisted
            .ready()
            .unwrap_err()
            .to_string()
            .contains("registry")
    );
    assert!(
        SidecarSpeech::new(config(dir.join("missing")))
            .ready()
            .is_err()
    );
    let ears = program(
        &dir,
        "ears.sh",
        &format!(
            "read -r line; echo '{}'; sleep 300",
            HELLO.replace("KIND", "transcribe")
        ),
    );
    assert!(SidecarSpeech::new(config(ears.clone())).ready().is_err());
    SidecarTranscriber::new(config(ears)).ready().unwrap();

    // One that can is started once: the call that follows uses the same one.
    fs::remove_file(dir.join("starts")).unwrap();
    let good = SidecarSpeech::new(config(voice(&dir, HELLO, 0)));
    good.ready().unwrap();
    good.ready().unwrap();
    assert_eq!(starts(&dir), 1);
    good.run(&say("x"), &dir.join("a.wav")).await.unwrap();
    assert_eq!(starts(&dir), 1);
}
