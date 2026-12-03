//! The Models screen's side of the door (E13): every provider and model the registry holds, with what
//! each makes, its price in a form the screen can say, when and where the price was read, whether a
//! key is needed and kept, and a check that runs only when a person asks for it.

use std::path::{Path, PathBuf};

use topslate_api::{Api, KeyNeed, PriceShown, ProviderCheck};
use topslate_data::catalog::Capability;

fn api() -> Api {
    Api::new(PathBuf::from(env!("CARGO_BIN_EXE_topslate")))
        .with_env(
            "TOPSLATE_FFMPEG_DIR",
            &Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../tools/ffmpeg/out/bin")
                .to_string_lossy(),
        )
        .with_env("TOPSLATE_KEYCHAIN", "off")
}

#[test]
fn every_provider_and_model_in_the_registry_is_listed_with_what_it_makes_and_its_price() {
    let providers = api().models();
    let ids: Vec<&str> = providers.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids[0], "stand-in", "the free placeholders first: {ids:?}");
    for id in ["gemini", "anthropic"] {
        assert!(ids.contains(&id), "{ids:?}");
    }
    let data = topslate_data::load().unwrap();
    let registry = topslate_providers::registry::Registry::built_in(&data);
    let listed: usize = providers.iter().map(|p| p.models.len()).sum();
    assert_eq!(listed, registry.entries.len(), "every model, once");

    let gemini = providers.iter().find(|p| p.id == "gemini").unwrap();
    assert_eq!(gemini.key, KeyNeed::NeedsKey { kept: false });
    let picture = gemini
        .models
        .iter()
        .find(|m| m.id == data.gemini.image.model)
        .unwrap();
    assert_eq!(picture.makes, vec![Capability::Image]);
    assert_eq!(picture.read_on, data.gemini.read_on);
    // The picture's price by size, exactly as the data file has it.
    match &picture.price {
        PriceShown::ByChoice { control, amounts } => {
            assert_eq!(control, "size");
            assert!(
                amounts
                    .iter()
                    .any(|(v, m)| v == "2k" && *m == data.gemini.image.price_2k)
            );
        }
        other => panic!("{other:?}"),
    }
    let stand_in = &providers[0];
    assert_eq!(stand_in.key, KeyNeed::NoKey);
    assert!(stand_in.models.iter().all(|m| m.price.is_free()));
    // The slow placeholders are there, made at a provider and waited for.
    assert!(
        stand_in
            .models
            .iter()
            .any(|m| m.makes == vec![Capability::Video] && m.slow)
    );
}

#[test]
fn models_can_be_found_by_what_they_make() {
    let api = api();
    let video = api.models_that_make(Capability::Video);
    assert!(!video.is_empty());
    assert!(
        video
            .iter()
            .all(|(_, m)| m.makes.contains(&Capability::Video))
    );
    assert!(
        api.models_that_make(Capability::BackgroundRemoval)
            .is_empty()
    );
}

#[test]
fn a_check_runs_only_when_asked_and_says_plainly_what_it_found() {
    let api = api();
    assert_eq!(api.check_provider("stand-in"), ProviderCheck::Ready);
    // No key kept (the Keychain is switched off here): said so, and nothing is sent anywhere.
    assert_eq!(api.check_provider("gemini"), ProviderCheck::NoKey);
    assert!(matches!(
        api.check_provider("no-such-provider"),
        ProviderCheck::Unknown
    ));
}
