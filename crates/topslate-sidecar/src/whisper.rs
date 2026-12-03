//! A sidecar that hears word timings with whisper.cpp (`whisper-cli`, MIT), run as a program of its
//! own. This code reads the protocol, has the recording made into what `whisper-cli` reads (16 kHz,
//! one channel, 16-bit WAV), runs it with one word to a segment, and turns its JSON into words.
//!
//! Nothing here downloads anything: the program and the model file must already be on the computer.

use std::ffi::OsString;
use std::io::{BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::Word;

/// Where `whisper-cli` is looked for: `TOPSLATE_WHISPER_CLI` if set (and then only there), else
/// Homebrew's two places. Never the `PATH`.
pub fn find_whisper_cli(from_env: Option<PathBuf>) -> Option<PathBuf> {
    match from_env {
        Some(path) => path.is_file().then_some(path),
        None => [
            "/opt/homebrew/bin/whisper-cli",
            "/usr/local/bin/whisper-cli",
        ]
        .into_iter()
        .map(PathBuf::from)
        .find(|p| p.is_file()),
    }
}

/// The arguments for one recording: one word to a segment, JSON out, no progress on screen.
pub fn arguments(
    model: &Path,
    wav: &Path,
    out_base: &Path,
    language: Option<&str>,
) -> Vec<OsString> {
    let mut args: Vec<OsString> = Vec::new();
    let mut pair = |flag: &str, value: OsString| {
        args.push(flag.into());
        args.push(value);
    };
    pair("-m", model.into());
    pair("-f", wav.into());
    pair("-of", out_base.into());
    pair("-l", language.unwrap_or("auto").into());
    pair("-ml", "1".into());
    args.extend(["-sow", "-oj", "-np"].map(OsString::from));
    args
}

/// Something whisper writes in a segment that is not speech: `[BLANK_AUDIO]`, `(music)`.
fn is_mark(text: &str) -> bool {
    (text.starts_with('[') && text.ends_with(']')) || (text.starts_with('(') && text.ends_with(')'))
}

/// The text of whisper's JSON file. A word is sometimes cut off in the middle of a
/// character, so the file is not valid UTF-8. Those bytes become the replacement
/// character and the words around them are kept.
pub fn text_of_output(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// The words in `whisper-cli`'s JSON (`-oj`), each kept inside the recording and in order.
/// Punctuation on its own joins the word before it.
pub fn words_from_json(text: &str, audio_ms: u64) -> Result<Vec<Word>, String> {
    let value: Value =
        serde_json::from_str(text).map_err(|e| format!("whisper's answer is not JSON: {e}"))?;
    let segments = value["transcription"]
        .as_array()
        .ok_or("whisper's answer has no `transcription` list")?;
    let mut words: Vec<Word> = Vec::new();
    for segment in segments {
        let (Some(from), Some(to), Some(said)) = (
            segment["offsets"]["from"].as_u64(),
            segment["offsets"]["to"].as_u64(),
            segment["text"].as_str(),
        ) else {
            return Err("a segment of whisper's answer has no times or no text".into());
        };
        let said = said.trim();
        if said.is_empty() || is_mark(said) {
            continue;
        }
        let end = to.min(audio_ms);
        if !said.chars().any(char::is_alphanumeric) {
            if let Some(last) = words.last_mut() {
                last.text.push_str(said);
                last.end_ms = last.end_ms.max(end);
            }
            continue;
        }
        let floor = words.last().map_or(0, |w| w.start_ms);
        let start = from.clamp(floor, end);
        words.push(Word {
            text: said.to_string(),
            start_ms: start,
            end_ms: end,
        });
    }
    Ok(words)
}

/// Makes a recording into 16 kHz, one channel, 16-bit WAV at the second path.
pub type Convert = Box<dyn Fn(&Path, &Path) -> Result<(), String>>;

/// What the sidecar needs to run.
pub struct WhisperSidecar {
    /// `whisper-cli`, if it was found.
    pub program: Option<PathBuf>,
    /// The model file, and the name it is known by.
    pub model: PathBuf,
    pub model_name: String,
    pub convert: Convert,
}

fn refuse(why: impl Into<String>) -> Value {
    json!({"ok": false, "error": why.into()})
}

/// The SHA-256 of a file, read a megabyte at a time.
fn sha256_of(path: &Path) -> Result<String, String> {
    let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hash = Sha256::new();
    let mut piece = vec![0u8; 1 << 20];
    loop {
        let read = file.read(&mut piece).map_err(|e| e.to_string())?;
        if read == 0 {
            break;
        }
        hash.update(&piece[..read]);
    }
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

impl WhisperSidecar {
    fn hello(&self) -> Value {
        let Some(_) = &self.program else {
            return refuse(
                "whisper-cli is not installed: install it with `brew install whisper-cpp` (whisper.cpp, MIT)",
            );
        };
        if !self.model.is_file() {
            return refuse(format!(
                "the model file `{}` is not there; `topslate models list` says where to get it",
                self.model.display()
            ));
        }
        match sha256_of(&self.model) {
            Ok(sha256) => json!({
                "ok": true,
                "name": "whisper-cpp",
                "protocol": 1,
                "kind": "transcribe",
                "languages": [],
                "model": {"file": self.model_name, "sha256": sha256},
                // Measured on an Apple M4 with the small model: about 0.9 GB, and 1 to 10 seconds
                // for 18 seconds of speech. Declared with room to spare.
                "peak_memory_mb": 1200,
                "seconds_per_audio_minute": 40.0,
                "cost_micros_per_audio_minute": 0,
            }),
            Err(e) => refuse(format!("the model file could not be read: {e}")),
        }
    }

    fn transcribe(&self, request: &Value) -> Value {
        let (Some(program), Some(audio), Some(audio_ms)) = (
            &self.program,
            request["audio"].as_str(),
            request["audio_ms"].as_u64(),
        ) else {
            return refuse("a transcribe request needs `audio` and `audio_ms`");
        };
        let work = std::env::temp_dir().join(format!(
            "studio-whisper-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        if let Err(e) = std::fs::create_dir(&work) {
            return refuse(format!("no place to work: {e}"));
        }
        let answer = (|| {
            let wav = work.join("audio.wav");
            (self.convert)(Path::new(audio), &wav)?;
            let base = work.join("out");
            let status = Command::new(program)
                .args(arguments(
                    &self.model,
                    &wav,
                    &base,
                    request["language"].as_str(),
                ))
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map_err(|e| format!("whisper-cli could not be started: {e}"))?;
            if !status.success() {
                return Err(format!("whisper-cli stopped ({status})"));
            }
            let bytes = std::fs::read(work.join("out.json"))
                .map_err(|e| format!("whisper-cli wrote no answer: {e}"))?;
            words_from_json(&text_of_output(&bytes), audio_ms)
        })();
        let _ = std::fs::remove_dir_all(&work);
        match answer {
            Ok(words) => json!({"ok": true, "words": words}),
            Err(why) => refuse(why),
        }
    }

    /// Answers requests on standard input until it is told to leave or the input ends.
    pub fn run(&self) {
        let stdin = std::io::stdin();
        let mut stdout = std::io::stdout();
        for line in stdin.lock().lines() {
            let Ok(line) = line else { break };
            let request: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
            let answer = match request["op"].as_str() {
                Some("hello") => self.hello(),
                Some("health") => json!({"ok": true}),
                Some("transcribe") => self.transcribe(&request),
                Some("shutdown") => break,
                _ => refuse("that is not something this sidecar does"),
            };
            if writeln!(stdout, "{answer}")
                .and_then(|()| stdout.flush())
                .is_err()
            {
                break;
            }
        }
    }
}
