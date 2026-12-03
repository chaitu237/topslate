//! The whisper.cpp sidecar's own parts, against `whisper-cli`'s real output for two recordings
//! (saved as fixtures: a Marathi and an English sample voice from Phase A).

use std::ffi::OsString;
use std::fs;
use std::path::Path;

use topslate_sidecar::whisper::{arguments, find_whisper_cli, text_of_output, words_from_json};

const MARATHI: &str = include_str!("fixtures/whisper-marathi.json");
const ENGLISH: &str = include_str!("fixtures/whisper-english.json");

#[test]
fn the_english_words_come_back_whole_in_order_with_their_punctuation() {
    let words = words_from_json(ENGLISH, 16_400).unwrap();
    let said: Vec<&str> = words.iter().map(|w| w.text.as_str()).collect();
    assert_eq!(said.len(), 37, "{said:?}");
    assert_eq!(&said[..4], ["Every", "lithium", "ion", "battery"]);
    assert_eq!(said.last(), Some(&"burn."));
    // The empty segment whisper starts with is not a word.
    assert!(words.iter().all(|w| !w.text.trim().is_empty()));
    let mut last = 0;
    for w in &words {
        assert!(
            w.start_ms >= last && w.start_ms <= w.end_ms && w.end_ms <= 16_400,
            "{w:?}"
        );
        last = w.start_ms;
    }
    assert_eq!((words[0].start_ms, words[0].end_ms), (320, 400));
}

#[test]
fn a_word_that_runs_past_the_end_of_the_recording_is_cut_at_the_end() {
    // whisper rounds its last segment up; this recording is 17,858 ms and the last word "ends" at
    // 18,000.
    let words = words_from_json(MARATHI, 17_858).unwrap();
    assert!(words.len() >= 30, "{}", words.len());
    let last = words.last().unwrap();
    assert_eq!(last.end_ms, 17_858);
    assert!(last.start_ms <= last.end_ms);
    assert!(
        words.iter().any(|w| w.text.contains("लित्यम")),
        "Devanagari is kept as it is"
    );
}

#[test]
fn punctuation_on_its_own_and_marks_that_are_not_words_are_not_words() {
    let json = r#"{"transcription":[
        {"offsets":{"from":0,"to":100},"text":" Hello"},
        {"offsets":{"from":100,"to":120},"text":" ,"},
        {"offsets":{"from":120,"to":400},"text":" world"},
        {"offsets":{"from":400,"to":900},"text":" [BLANK_AUDIO]"},
        {"offsets":{"from":900,"to":950},"text":" (music)"},
        {"offsets":{"from":950,"to":990},"text":"।"},
        {"offsets":{"from":990,"to":1200},"text":" again"}]}"#;
    let words = words_from_json(json, 2_000).unwrap();
    let said: Vec<(&str, u64, u64)> = words
        .iter()
        .map(|w| (w.text.as_str(), w.start_ms, w.end_ms))
        .collect();
    assert_eq!(
        said,
        [
            ("Hello,", 0, 120),
            ("world।", 120, 990),
            ("again", 990, 1200)
        ]
    );
}

#[test]
fn a_word_cut_off_mid_character_does_not_throw_the_other_words_away() {
    // whisper.cpp sometimes ends a Devanagari word on a half-written character, so the
    // file is not valid UTF-8. Seen on the Marathi talk: the bytes E0 A4 (the start of
    // a character) and then the closing quote. The words around that one are still heard.
    let mut raw = br#"{"transcription":[
        {"offsets":{"from":0,"to":200},"text":" hello"},
        {"offsets":{"from":400,"to":900},"text":" "#
        .to_vec();
    raw.extend_from_slice(&[0xE0, 0xA4]);
    raw.extend_from_slice(
        br#""},
        {"offsets":{"from":1000,"to":1400},"text":" again"}
    ]}"#,
    );
    let words = words_from_json(&text_of_output(&raw), 2_000).unwrap();
    let said: Vec<&str> = words.iter().map(|w| w.text.as_str()).collect();
    assert!(said.iter().any(|w| w.starts_with("hello")), "{said:?}");
    assert!(said.contains(&"again"), "{said:?}");
}

#[test]
fn whisper_output_that_is_not_its_json_is_an_error() {
    for bad in [
        "",
        "not json",
        r#"{"result":{}}"#,
        r#"{"transcription":[{"text":"x"}]}"#,
    ] {
        assert!(words_from_json(bad, 1000).is_err(), "{bad}");
    }
    // Nothing heard is no words, not an error.
    assert!(
        words_from_json(r#"{"transcription":[]}"#, 1000)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn whisper_cli_is_asked_for_one_word_a_segment_in_the_language_given() {
    let args = arguments(
        Path::new("/m/ggml-small.bin"),
        Path::new("/t/a.wav"),
        Path::new("/t/a"),
        Some("hi"),
    );
    let joined: Vec<String> = args
        .iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let pairs = |flag: &str| {
        joined
            .iter()
            .position(|a| a == flag)
            .map(|i| joined[i + 1].clone())
    };
    assert_eq!(pairs("-m").as_deref(), Some("/m/ggml-small.bin"));
    assert_eq!(pairs("-f").as_deref(), Some("/t/a.wav"));
    assert_eq!(pairs("-of").as_deref(), Some("/t/a"));
    assert_eq!(pairs("-l").as_deref(), Some("hi"));
    assert_eq!(pairs("-ml").as_deref(), Some("1"));
    for flag in ["-sow", "-oj", "-np"] {
        assert!(joined.contains(&flag.to_string()), "{flag}: {joined:?}");
    }
    let auto = arguments(Path::new("/m"), Path::new("/a.wav"), Path::new("/a"), None);
    let auto: Vec<OsString> = auto;
    let i = auto.iter().position(|a| a == "-l").unwrap();
    assert_eq!(auto[i + 1], "auto");
}

#[test]
fn whisper_cli_is_found_where_it_was_put_and_never_on_the_path() {
    let tmp = tempfile::tempdir().unwrap();
    let program = tmp.path().join("whisper-cli");
    fs::write(&program, "").unwrap();
    assert_eq!(find_whisper_cli(Some(program.clone())), Some(program));
    // A setting that names nothing is not used, and no other place is guessed instead.
    let missing = tmp.path().join("nothing");
    assert_eq!(find_whisper_cli(Some(missing)), None);
}

#[test]
fn a_word_whisper_places_before_the_one_it_follows_is_moved_so_the_words_stay_in_order() {
    // The protocol refuses words out of order, so the sidecar must never send them.
    let json = r#"{"transcription":[
        {"offsets":{"from":500,"to":800},"text":" one"},
        {"offsets":{"from":300,"to":900},"text":" two"},
        {"offsets":{"from":950,"to":1000},"text":" three"}]}"#;
    let words = words_from_json(json, 2_000).unwrap();
    let times: Vec<(u64, u64)> = words.iter().map(|w| (w.start_ms, w.end_ms)).collect();
    assert_eq!(times, [(500, 800), (500, 900), (950, 1000)]);
}
