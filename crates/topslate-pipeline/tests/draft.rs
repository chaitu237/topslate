//! The free placeholder script (`topslate draft`): the person's own words, one scene a sentence,
//! written on this computer with no model, no call and no cost.

use std::path::PathBuf;
use std::sync::Arc;

use topslate_core::{MIN_SCENE_DURATION, Micros};
use topslate_data::DraftSettings;
use topslate_jobs::{Caps, MemoryLedger, TokioPause};
use topslate_media::Ffmpeg;
use topslate_pipeline::{Engine, RunnerParts, draft_parts};
use topslate_providers::fake;
use topslate_secrets::Redactor;
use topslate_spec::VideoSpec;
use topslate_store::ProjectStore;

fn settings() -> DraftSettings {
    DraftSettings {
        max_scenes: 4,
        max_words: 8,
        words_a_minute: 150,
    }
}

#[test]
fn each_sentence_is_a_scene_and_the_words_are_the_persons_own() {
    let parts = draft_parts(
        "Chai is made at dawn. The stall opens at six! Who comes first?",
        &settings(),
    );
    assert_eq!(
        parts,
        vec![
            "Chai is made at dawn.",
            "The stall opens at six!",
            "Who comes first?"
        ]
    );
}

#[test]
fn a_colon_or_a_semicolon_starts_a_new_scene() {
    let parts = draft_parts(
        "A tea stall at dawn: how a small shop holds a neighbourhood together",
        &settings(),
    );
    assert_eq!(
        parts,
        vec![
            "A tea stall at dawn",
            "How a small shop holds a neighbourhood together"
        ]
    );
}

#[test]
fn a_long_sentence_is_split_at_a_comma_and_else_by_its_words() {
    let parts = draft_parts(
        "The kettle boils before sunrise, the milk arrives on a bicycle, and the first customer is always the postman",
        &settings(),
    );
    assert!(parts.len() >= 3, "{parts:?}");
    for part in &parts {
        assert!(part.split_whitespace().count() <= 8, "{part}");
    }
    let joined = parts.join(" ").to_lowercase();
    for word in ["kettle", "bicycle", "postman"] {
        assert!(joined.contains(word), "{joined}");
    }
    // No commas: cut by words.
    let parts = draft_parts(
        "one two three four five six seven eight nine ten eleven",
        &settings(),
    );
    assert_eq!(parts.len(), 2);
}

#[test]
fn more_sentences_than_scenes_are_joined_with_their_neighbours_and_no_word_is_lost() {
    let text = "One. Two. Three. Four. Five. Six. Seven.";
    let parts = draft_parts(text, &settings());
    assert_eq!(parts.len(), 4);
    let words: Vec<&str> = parts.iter().flat_map(|p| p.split_whitespace()).collect();
    assert_eq!(words.join(" "), text);
}

#[test]
fn hindi_and_marathi_sentences_end_at_the_danda() {
    let parts = draft_parts("सुबह चाय बनती है। दुकान छह बजे खुलती है।", &settings());
    assert_eq!(parts, vec!["सुबह चाय बनती है।", "दुकान छह बजे खुलती है।"]);
}

#[test]
fn nothing_but_spaces_and_marks_gives_no_scenes() {
    assert!(draft_parts("   ... !! ", &settings()).is_empty());
}

#[test]
fn a_project_gets_the_draft_written_into_its_script_and_spends_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let dir: PathBuf = tmp.path().join("tea.topslate");
    let spec = VideoSpec::from_brief(
        "A tea stall at dawn",
        "A tea stall at dawn",
        "A tea stall at dawn: how a small shop holds a neighbourhood together",
        "proj_draft_test",
    )
    .unwrap();
    drop(ProjectStore::create(&dir, &spec).unwrap());
    let ffmpeg = Ffmpeg::locate().unwrap();
    let engine = Engine::open(
        &dir,
        fake::providers(&ffmpeg),
        ffmpeg,
        topslate_data::load().unwrap(),
        RunnerParts {
            caps: Caps::default(),
            ledger: Arc::new(MemoryLedger::default()),
            pause: Arc::new(TokioPause),
            redactor: Redactor::default(),
        },
    )
    .unwrap();
    let report = engine.draft().unwrap();
    assert_eq!(report.scenes_written, 2);
    assert_eq!(report.spent, Micros::ZERO);
    drop(engine);

    let store = ProjectStore::open(&dir).unwrap();
    let scenes = &store.project().sequence.scenes;
    assert_eq!(scenes[0].narration, "A tea stall at dawn");
    assert_eq!(
        scenes[1].narration,
        "How a small shop holds a neighbourhood together"
    );
    assert_eq!(scenes[1].title, "How a small shop holds a");
    for scene in scenes {
        assert!(scene.duration >= MIN_SCENE_DURATION);
        assert!(scene.picture.is_none() && scene.voice.is_none());
    }
    // The script file on disk says the same, so the person can read and change it.
    let file = std::fs::read_to_string(dir.join("video.spec.md")).unwrap();
    assert!(file.contains("neighbourhood together"), "{file}");
    // Nothing was asked of any provider.
    assert!(store.jobs().unwrap().is_empty());
}
