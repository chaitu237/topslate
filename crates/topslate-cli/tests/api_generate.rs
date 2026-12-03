//! The Generate screen's side of the door (E14): which models can be run, the price first, making one
//! picture, voice or music track, and the project's history. Through the real `topslate` program, with
//! stand-ins so nothing is spent.

use std::path::{Path, PathBuf};

use topslate_api::{Api, GenKind, GenModel, MakeAnswer, MakeAsk};
use topslate_core::Micros;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn api() -> Api {
    Api::new(PathBuf::from(env!("CARGO_BIN_EXE_topslate")))
        .with_env(
            "TOPSLATE_FFMPEG_DIR",
            &root().join("tools/ffmpeg/out/bin").to_string_lossy(),
        )
        .with_env("TOPSLATE_KEYCHAIN", "off")
}

fn project(tmp: &Path) -> PathBuf {
    api()
        .create_from_idea(tmp, "Chai is made at dawn.")
        .unwrap()
        .dir
}

fn ask(kind: GenKind, model: GenModel, prompt: &str) -> MakeAsk {
    MakeAsk {
        kind,
        model,
        prompt: prompt.into(),
        shape: None,
        voice: None,
    }
}

#[test]
fn the_models_listed_are_the_ones_the_program_can_run_named_from_the_data_files() {
    let models = api().generate_models();
    let data = topslate_data::load().unwrap();
    for kind in [GenKind::Picture, GenKind::Voice, GenKind::Music] {
        let of_kind: Vec<_> = models.iter().filter(|m| m.kind == kind).collect();
        // A free placeholder for every kind, usable with no key.
        assert!(
            of_kind
                .iter()
                .any(|m| m.model == GenModel::StandIn && m.free && !m.needs_key),
            "{kind:?}: {of_kind:?}"
        );
        // And the provider's own model, priced and needing a key, by the name in the data file.
        let named = match kind {
            GenKind::Picture => &data.gemini.image.model,
            GenKind::Voice => &data.gemini.speech.model,
            GenKind::Music => &data.gemini.music.model,
        };
        assert!(
            of_kind.iter().any(|m| m.model == GenModel::Provider
                && &m.name == named
                && !m.free
                && m.needs_key),
            "{kind:?}: {of_kind:?}"
        );
    }
}

#[test]
fn the_price_comes_first_and_a_priced_make_waits_for_a_yes_of_that_amount() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = project(tmp.path());
    let api = api();
    let asked = ask(
        GenKind::Picture,
        GenModel::PricedStandIn,
        "A clay cup of chai",
    );
    let price = api.make_price(&dir, &asked).unwrap();
    assert!(price > Micros::ZERO);
    // No yes: the price comes back and nothing is made.
    match api.make_one(&dir, &asked, None).unwrap() {
        MakeAnswer::NeedsYes { estimate } => assert_eq!(estimate, price),
        other => panic!("{other:?}"),
    }
    assert!(api.history(&dir).unwrap().is_empty());
    // A yes of that amount: made, and it cost what was shown.
    match api.make_one(&dir, &asked, Some(price)).unwrap() {
        MakeAnswer::Made(made) => {
            assert_eq!(made.spent, price);
            assert!(made.file.is_file());
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_history_lists_what_was_made_newest_first_with_its_words() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = project(tmp.path());
    let api = api();
    for (kind, words) in [
        (GenKind::Picture, "A clay cup of chai"),
        (GenKind::Voice, "The stall opens at six."),
    ] {
        let answer = api
            .make_one(&dir, &ask(kind, GenModel::StandIn, words), None)
            .unwrap();
        assert!(matches!(answer, MakeAnswer::Made(_)), "{answer:?}");
    }
    let history = api.history(&dir).unwrap();
    assert_eq!(history.len(), 2, "{history:?}");
    assert_eq!(history[0].kind, GenKind::Voice);
    assert_eq!(history[0].prompt, "The stall opens at six.");
    assert_eq!(history[1].kind, GenKind::Picture);
    assert_eq!(history[1].prompt, "A clay cup of chai");
    for item in &history {
        assert!(item.file.as_ref().is_some_and(|f| f.is_file()), "{item:?}");
        assert_eq!(item.spent, Micros::ZERO);
    }
}

#[test]
fn nothing_to_make_from_is_refused_before_the_program_runs() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = project(tmp.path());
    let refused = api().make_one(&dir, &ask(GenKind::Music, GenModel::StandIn, "  "), None);
    assert!(refused.is_err(), "{refused:?}");
}
