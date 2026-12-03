//! A stand-in sidecar: it speaks the protocol and uses no model. As a voice it writes a quiet tone,
//! 400 ms for each word; as a recogniser it returns the words of the script it was given (or
//! "word"), spread evenly over the recording. It is for tests and for trying the sidecar path for
//! free, and it is the shortest example of how a sidecar is written.

use crate::Kind;
use std::io::{BufRead, Write};

use serde_json::{Value, json};

const RATE: u32 = 24_000;
const MS_PER_WORD: u64 = 400;

/// A mono 16-bit WAV file holding a quiet 220 Hz tone of this length.
fn tone(ms: u64) -> Vec<u8> {
    let samples = (u64::from(RATE) * ms / 1000) as u32;
    let data_len = samples * 2;
    let mut wav = Vec::with_capacity(44 + data_len as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_len).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // one channel
    wav.extend_from_slice(&RATE.to_le_bytes());
    wav.extend_from_slice(&(RATE * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    for n in 0..samples {
        let t = f64::from(n) / f64::from(RATE);
        let sample = ((t * 220.0 * std::f64::consts::TAU).sin() * 3000.0) as i16;
        wav.extend_from_slice(&sample.to_le_bytes());
    }
    wav
}

fn refuse(why: impl Into<String>) -> Value {
    json!({"ok": false, "error": why.into()})
}

fn speech(request: &Value) -> Value {
    let (Some(text), Some(out)) = (request["text"].as_str(), request["out"].as_str()) else {
        return refuse("a speech request needs `text` and `out`");
    };
    let ms = MS_PER_WORD * text.split_whitespace().count().max(1) as u64;
    // A new file only: never through something that is already there.
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(out)
        .and_then(|mut file| file.write_all(&tone(ms)));
    match written {
        Ok(()) => json!({"ok": true, "out": out, "audio_ms": ms}),
        Err(e) => refuse(format!("the recording could not be written: {e}")),
    }
}

fn transcribe(request: &Value) -> Value {
    let Some(audio_ms) = request["audio_ms"].as_u64().filter(|ms| *ms > 0) else {
        return refuse("a transcribe request needs `audio_ms` above 0");
    };
    let said: Vec<String> = match request["hint"].as_str() {
        Some(hint) if !hint.trim().is_empty() => {
            hint.split_whitespace().map(str::to_string).collect()
        }
        _ => vec!["word".to_string(); (audio_ms / MS_PER_WORD).max(1) as usize],
    };
    let each = audio_ms / said.len() as u64;
    let words: Vec<Value> = said
        .iter()
        .enumerate()
        .map(|(i, text)| {
            let start = each * i as u64;
            json!({"text": text, "start_ms": start, "end_ms": start + each})
        })
        .collect();
    json!({"ok": true, "words": words})
}

/// A sidecar that cannot work: it answers every request with this reason, so the studio hears why
/// in words instead of seeing a program that stops.
pub fn refuse_all(reason: &str) {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let request: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
        if request["op"] == "shutdown" {
            break;
        }
        if writeln!(stdout, "{}", refuse(reason))
            .and_then(|()| stdout.flush())
            .is_err()
        {
            break;
        }
    }
}

/// Answers requests on standard input until it is told to leave or the input ends.
pub fn run(kind: Kind) {
    let kind = match kind {
        Kind::Speech => "speech",
        Kind::Transcribe => "transcribe",
    };
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let request: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
        let answer = match request["op"].as_str() {
            Some("hello") => json!({
                "ok": true,
                "name": format!("standin-{kind}"),
                "protocol": 1,
                "kind": kind,
                "languages": [],
                // No model, unless one is named for trying the registry check:
                // TOPSLATE_STANDIN_MODEL_SHA256 makes the stand-in say it uses a file with that hash.
                "model": std::env::var("TOPSLATE_STANDIN_MODEL_SHA256").ok().map(|sha256| {
                    json!({"file": "stand-in-model.bin", "sha256": sha256})
                }),
                "peak_memory_mb": 16,
                "seconds_per_audio_minute": 1.0,
                "cost_micros_per_audio_minute": 0,
            }),
            Some("health") => json!({"ok": true}),
            Some("speech") if kind == "speech" => speech(&request),
            Some("transcribe") if kind == "transcribe" => transcribe(&request),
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
