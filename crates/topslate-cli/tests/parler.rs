//! `topslate sidecar parler`: the Indic Parler-TTS voice, run with the system's Python in the script's
//! no-model mode (`TOPSLATE_PARLER_FAKE=1`, standard library only). The real model is tried by the
//! ignored test at the end.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use assert_cmd::Command;
use serde_json::{Value, json};

const SCRIPT: &str = include_str!("../../../tools/parler/sidecar.py");

struct Place {
    _tmp: tempfile::TempDir,
    sidecars: PathBuf,
    models: PathBuf,
}

fn place(with_model: bool) -> Place {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().canonicalize().unwrap();
    let (sidecars, models) = (dir.join("sidecars"), dir.join("models"));
    fs::create_dir_all(&sidecars).unwrap();
    let model = models.join("indic-parler-tts");
    fs::create_dir_all(&model).unwrap();
    if with_model {
        fs::write(model.join("config.json"), "{}").unwrap();
        fs::write(model.join("model.safetensors"), "test").unwrap();
    }
    Place {
        _tmp: tmp,
        sidecars,
        models,
    }
}

fn studio(p: &Place, python: &str) -> Command {
    let mut command = assert_cmd::cargo::cargo_bin_cmd!("topslate");
    command
        .env("TOPSLATE_SIDECARS_DIR", &p.sidecars)
        .env("TOPSLATE_MODELS_DIR", &p.models)
        .env("TOPSLATE_PARLER_PYTHON", python)
        .env("TOPSLATE_PARLER_FAKE", "1")
        .env("TOPSLATE_KEYCHAIN", "off")
        .args([
            "sidecar",
            "parler",
            "--speaker",
            "hi=Divya",
            "--speaker",
            "mr=Sunita",
        ])
        .args(["--known", "hi=Rohit,Divya,Aman,Rani"])
        .args(["--known", "mr=Sanjay,Sunita,Nikhil,Radha,Varun,Isha"])
        .timeout(Duration::from_secs(60));
    command
}

fn talk(p: &Place, python: &str, requests: &[Value]) -> Vec<Value> {
    let input: String = requests.iter().map(|r| format!("{r}\n")).collect();
    let output = studio(p, python).write_stdin(input).output().unwrap();
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{e}: {l}")))
        .collect()
}

fn hello() -> Value {
    json!({"op": "hello", "protocol": 1})
}

#[test]
fn it_says_hello_with_the_hash_of_the_model_file_and_its_languages() {
    let p = place(true);
    let answers = talk(&p, "python3", &[hello()]);
    assert_eq!(answers[0]["ok"], true, "{}", answers[0]);
    assert_eq!(answers[0]["kind"], "speech");
    assert_eq!(answers[0]["cost_micros_per_audio_minute"], 0);
    assert_eq!(answers[0]["languages"], json!(["hi", "mr"]));
    // The SHA-256 of the four bytes "test".
    assert_eq!(
        answers[0]["model"]["sha256"],
        "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08"
    );
    // The script run is the one in the program.
    assert_eq!(
        fs::read_to_string(p.sidecars.join("parler/sidecar.py")).unwrap(),
        SCRIPT
    );
}

#[test]
fn a_line_is_spoken_by_the_languages_speaker_with_the_wording_from_the_data_and_offline() {
    let p = place(true);
    let out = |n: &str| p.sidecars.join(n);
    let answers = talk(
        &p,
        "python3",
        &[
            hello(),
            json!({"op": "speech", "text": "नमस्ते दुनिया", "language": "hi", "voice": "Kore", "out": out("a.wav")}),
            json!({"op": "speech", "text": "नमस्कार जग", "language": "mr", "voice": "Kore", "out": out("b.wav")}),
            json!({"op": "speech", "text": "नमस्कार", "language": "mr", "voice": "Sanjay", "out": out("c.wav")}),
        ],
    );
    assert_eq!(answers[1]["speaker"], "Divya", "{}", answers[1]);
    assert_eq!(answers[2]["speaker"], "Sunita", "{}", answers[2]);
    assert_eq!(
        answers[3]["speaker"], "Sanjay",
        "a voice the model knows is kept: {}",
        answers[3]
    );
    let wording = include_str!("../../../data/prompts/parler-voice.v1.txt").trim();
    assert_eq!(
        answers[1]["description"],
        wording.replace("{speaker}", "Divya")
    );
    assert_eq!(
        answers[1]["offline"], "1",
        "nothing may be fetched while a video is made"
    );
    assert_eq!(
        answers[1]["hf_home"],
        p.sidecars.join("parler/hf").to_str().unwrap()
    );
    assert_eq!(answers[1]["audio_ms"], 800);
    assert_eq!(&fs::read(out("a.wav")).unwrap()[..4], b"RIFF");
}

#[test]
fn a_missing_model_or_a_missing_python_is_said_in_words_in_the_hello() {
    let p = place(false);
    let answers = talk(&p, "python3", &[hello()]);
    assert_eq!(answers[0]["ok"], false);
    assert!(
        answers[0]["error"]
            .as_str()
            .unwrap()
            .contains("tools/parler/README.md"),
        "{}",
        answers[0]
    );

    let p = place(true);
    let missing = p.sidecars.join("no-python");
    let answers = talk(
        &p,
        missing.to_str().unwrap(),
        &[hello(), json!({"op": "health"})],
    );
    assert_eq!(answers[0]["ok"], false);
    let said = answers[0]["error"].as_str().unwrap();
    assert!(
        said.contains("not installed") && said.contains("tools/parler/README.md"),
        "{said}"
    );
}

#[test]
fn an_older_script_left_in_the_folder_is_replaced_by_the_programs_own() {
    let p = place(true);
    let script = p.sidecars.join("parler/sidecar.py");
    fs::create_dir_all(script.parent().unwrap()).unwrap();
    fs::write(&script, "print('an older sidecar')\n").unwrap();
    let answers = talk(&p, "python3", &[hello()]);
    assert_eq!(answers[0]["ok"], true, "{}", answers[0]);
    assert_eq!(fs::read_to_string(&script).unwrap(), SCRIPT);
}

/// The real model: three short lines, with the environment in `~/Library/Application Support`.
/// Run by hand: `cargo test -p topslate-cli --test parler -- --ignored --nocapture`.
#[test]
#[ignore = "needs the Parler-TTS environment and its 3.75 GB model, which are not in the repository"]
fn the_real_model_speaks_hindi_and_marathi() {
    let home = PathBuf::from(std::env::var("HOME").unwrap());
    let out = tempfile::tempdir().unwrap();
    let mut command = assert_cmd::cargo::cargo_bin_cmd!("topslate");
    command
        .args([
            "sidecar",
            "parler",
            "--speaker",
            "hi=Divya",
            "--speaker",
            "mr=Sunita",
        ])
        .timeout(Duration::from_secs(1200));
    let lines = [
        (
            "hi",
            "आज हर लिथियम आयन बैटरी अपने आयनों को एक ज्वलनशील तरल से गुज़ारती है।",
        ),
        (
            "mr",
            "आज प्रत्येक लिथियम आयन बॅटरी तिचे आयन एका ज्वलनशील द्रवातून नेते.",
        ),
    ];
    let mut input = format!("{}\n", hello());
    for (i, (language, text)) in lines.iter().enumerate() {
        input.push_str(&format!(
            "{}\n",
            json!({"op": "speech", "text": text, "language": language, "voice": "Kore", "out": out.path().join(format!("{i}.wav"))})
        ));
    }
    let output = command.write_stdin(input).output().unwrap();
    let answers: Vec<Value> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    println!("{answers:#?}");
    assert_eq!(answers[0]["ok"], true);
    for answer in &answers[1..] {
        assert_eq!(answer["ok"], true, "{answer}");
        assert!(answer["audio_ms"].as_u64().unwrap() > 1000, "{answer}");
    }
    let _ = Path::new(&home);
}
