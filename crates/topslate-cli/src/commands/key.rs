//! `topslate key`: the API key lives in the macOS Keychain and nowhere else.

use std::io::IsTerminal;
use std::time::Instant;

use topslate_core::{Aspect, Micros};
use topslate_pipeline::Options;
use topslate_providers::gemini::{Gemini, KEY_NAME};
use topslate_providers::{ImageRequest, ImageSize, SpeechRequest, TranscribeRequest};
use topslate_secrets::{KeychainStore, Secret, SecretStore};

use super::{data, ffmpeg};
use crate::args::{KeyAction, KeyProvider};
use crate::output::{Failure, dollars_up, print_json};

pub const NO_KEY: &str = "No Gemini API key is stored.\n\
    Add one with: topslate key set gemini\n\
    (or add --stand-in to use free placeholders instead).";

/// Setting `TOPSLATE_KEYCHAIN=off` makes the tool behave as if no key exists
/// and never touch the Keychain; tests use it.
fn keychain_off() -> bool {
    std::env::var("TOPSLATE_KEYCHAIN").is_ok_and(|v| v == "off")
}

fn secret_error(e: topslate_secrets::SecretError) -> Failure {
    Failure::Failed(format!("The Keychain could not be used: {e}"))
}

/// The stored key, if there is one.
pub fn load() -> Result<Option<Secret>, Failure> {
    if keychain_off() {
        return Ok(None);
    }
    KeychainStore::new().get(KEY_NAME).map_err(secret_error)
}

/// The key stored under `name`, for a text service other than Gemini. None when there is none, or
/// when the Keychain is switched off.
pub fn load_named(name: &str) -> Result<Option<Secret>, Failure> {
    if keychain_off() {
        return Ok(None);
    }
    KeychainStore::new().get(name).map_err(secret_error)
}

/// Whether a key is stored, without keeping it.
pub fn exists() -> Result<bool, Failure> {
    Ok(load()?.is_some())
}

/// Where a key is kept and what to call it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Slot {
    /// "Gemini", "Anthropic", or the profile's name.
    pub label: String,
    /// The name in the Keychain.
    pub keychain_name: String,
    /// The command that stores it, for the message that says there is none.
    pub command: String,
}

/// Which key a command is about. Only a text service with a key (a profile with `key_name`) has one;
/// `--profile` means nothing for the other two.
pub(crate) fn slot(
    provider: KeyProvider,
    profile: Option<&str>,
    data: &topslate_data::Data,
) -> Result<Slot, Failure> {
    match (provider, profile) {
        (KeyProvider::Gemini, None) => Ok(Slot {
            label: "Gemini".into(),
            keychain_name: KEY_NAME.into(),
            command: "topslate key set gemini".into(),
        }),
        (KeyProvider::Anthropic, None) => Ok(Slot {
            label: "Anthropic".into(),
            keychain_name: data.anthropic.key_name.clone(),
            command: "topslate key set anthropic".into(),
        }),
        (KeyProvider::Gemini | KeyProvider::Anthropic, Some(_)) => Err(Failure::Usage(
            "`--profile` is only for `openai-compatible`: Gemini and Anthropic each have one key."
                .into(),
        )),
        (KeyProvider::OpenaiCompatible, None) => Err(Failure::Usage(format!(
            "A text service needs `--profile NAME`. The ones in data/providers/openai-compatible.toml are: {}.",
            data.compatible.names().join(", ")
        ))),
        (KeyProvider::OpenaiCompatible, Some(name)) => {
            let profile = data.compatible.profile(name).ok_or_else(|| {
                Failure::Usage(format!(
                    "`{name}` is not a text service this program knows. The ones in data/providers/openai-compatible.toml are: {}.",
                    data.compatible.names().join(", ")
                ))
            })?;
            let keychain_name = profile.key_name.clone().ok_or_else(|| {
                Failure::Usage(format!(
                    "The text service `{name}` runs on this computer and needs no key."
                ))
            })?;
            Ok(Slot {
                label: name.to_string(),
                keychain_name,
                command: format!("topslate key set openai-compatible --profile {name}"),
            })
        }
    }
}

/// What a free check of an Anthropic key found.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct AnthropicReport {
    /// Every model the key can list.
    pub listed: Vec<String>,
    /// Models the data file has a price for that the list does not contain.
    pub missing: Vec<String>,
}

/// Asks Anthropic for the models the key can use (free). A key that is refused is said to be.
pub(crate) async fn anthropic_report(
    client: &topslate_providers::anthropic::Anthropic,
) -> Result<AnthropicReport, Failure> {
    let listed = client.list_models().await.map_err(|e| match e {
        topslate_providers::ProviderError::Auth => {
            Failure::Failed("The Anthropic key was not accepted.".to_string())
        }
        other => Failure::Failed(format!(
            "The Anthropic model list could not be read: {other}"
        )),
    })?;
    let missing = client
        .configured_models()
        .into_iter()
        .filter(|m| !listed.contains(m))
        .collect();
    Ok(AnthropicReport { listed, missing })
}

pub async fn run(json: bool, action: &KeyAction) -> Result<(), Failure> {
    let data = data()?;
    match action {
        KeyAction::Set { provider, profile } => {
            set(json, &slot(*provider, profile.as_deref(), &data)?)
        }
        KeyAction::Delete { provider, profile } => {
            delete(json, &slot(*provider, profile.as_deref(), &data)?)
        }
        KeyAction::Test {
            provider: KeyProvider::Gemini,
            profile,
            spend,
            approve,
        } => {
            slot(KeyProvider::Gemini, profile.as_deref(), &data)?;
            test(json, *spend, *approve).await
        }
        KeyAction::Test {
            provider,
            profile,
            spend,
            ..
        } => {
            let found = slot(*provider, profile.as_deref(), &data)?;
            if *spend {
                return Err(Failure::Usage(
                    "A paid test exists for Gemini only; this one is the free check.".into(),
                ));
            }
            match provider {
                KeyProvider::Anthropic => test_anthropic(json, &data, &found).await,
                _ => Err(Failure::Usage(format!(
                    "There is no test for `{}` yet: the first real use shows whether the key works.",
                    found.label
                ))),
            }
        }
    }
}

/// The free check of an Anthropic key: it is accepted, and which of the priced models it can list.
async fn test_anthropic(
    json: bool,
    data: &topslate_data::Data,
    found: &Slot,
) -> Result<(), Failure> {
    let key = load_named(&found.keychain_name)?.ok_or_else(|| {
        Failure::Failed(format!(
            "No {} API key is stored.\nAdd one with: {}",
            found.label, found.command
        ))
    })?;
    let client =
        topslate_providers::anthropic::Anthropic::new(data.anthropic.clone(), None, key, None)
            .map_err(|e| Failure::Failed(e.to_string()))?;
    let report = anthropic_report(&client).await?;
    let mut lines = vec!["The key is accepted.".to_string()];
    if report.missing.is_empty() {
        lines.push("Every model in data/providers/anthropic.toml is in the key's list.".into());
    } else {
        lines.push(format!(
            "Not in the key's list: {}.",
            report.missing.join(", ")
        ));
    }
    if json {
        print_json(&serde_json::json!({
            "key": "accepted",
            "models_not_listed": report.missing,
            "models": report.listed,
        }));
    } else {
        println!("{}", lines.join("\n"));
    }
    Ok(())
}

fn set(json: bool, slot: &Slot) -> Result<(), Failure> {
    if !std::io::stdin().is_terminal() {
        return Err(Failure::Usage(
            "The key is typed at a hidden prompt, so this must run in a terminal.\n\
             It is never read from a pipe, a file or an argument."
                .to_string(),
        ));
    }
    if keychain_off() {
        return Err(Failure::Failed(
            "The Keychain is switched off (TOPSLATE_KEYCHAIN=off).".to_string(),
        ));
    }
    let typed = rpassword::prompt_password(format!(
        "Paste the {} API key (nothing is shown): ",
        slot.label
    ))
    .map_err(|e| Failure::Failed(format!("Could not read the key: {e}")))?;
    let typed = typed.trim().to_string();
    if typed.len() < 20 {
        return Err(Failure::Usage(
            "That is too short to be an API key. Nothing was stored.".to_string(),
        ));
    }
    KeychainStore::new()
        .set(&slot.keychain_name, Secret::new(typed))
        .map_err(secret_error)?;
    say(
        json,
        "stored",
        "The key is stored in the macOS Keychain. It is never written to a file or shown.",
    );
    Ok(())
}

fn delete(json: bool, slot: &Slot) -> Result<(), Failure> {
    if !keychain_off() {
        KeychainStore::new()
            .delete(&slot.keychain_name)
            .map_err(secret_error)?;
    }
    say(json, "deleted", "No key is stored now.");
    Ok(())
}

fn say(json: bool, status: &str, text: &str) {
    if json {
        print_json(&serde_json::json!({ "key": status }));
    } else {
        println!("{text}");
    }
}

/// The paid steps of the smoke test: one small picture, a five-word voice
/// recording and its transcription.
async fn test(json: bool, spend: bool, approve: Option<Micros>) -> Result<(), Failure> {
    let data = data()?;
    let picture = ImageRequest {
        prompt: "A plain red circle on a white background. No text.".into(),
        aspect: Aspect::Landscape,
        size: ImageSize::K1,
        prompt_version: "smoke.v1".into(),
    };
    let speech = SpeechRequest {
        text: "Testing one two three four.".into(),
        voice: Options::default().voice,
        language: None,
        prompt_version: "smoke.v1".into(),
    };
    // Priced from the price file, so approval is asked for before anything else happens.
    let estimate = topslate_providers::pricing::image(&data.gemini, picture.size)
        + topslate_providers::pricing::speech(&data.gemini, speech.text.split_whitespace().count())
        + topslate_providers::pricing::transcribe(
            &data.gemini,
            topslate_core::Flicks::from_millis(5_000),
        );
    if spend && approve.is_none_or(|allowed| estimate > allowed) {
        return Err(Failure::NeedsApproval {
            estimate,
            message: format!(
                "The paid test makes one small picture, one short recording and one transcription: about {estimate}.\n\
                 To go ahead, run it again with: topslate key test gemini --spend --approve {}",
                dollars_up(estimate)
            ),
        });
    }

    let key = load()?.ok_or_else(|| Failure::Failed(NO_KEY.to_string()))?;
    let gemini =
        Gemini::new(data.gemini.clone(), key, None).map_err(|e| Failure::Failed(e.to_string()))?;
    let providers = gemini.clone().providers();

    // Free part: the key is accepted and the configured models exist.
    let report = gemini.model_report().await.map_err(|e| {
        Failure::Failed(format!(
            "The key was not accepted or the list could not be read: {e}"
        ))
    })?;
    let missing = report.missing.clone();
    // Every Gemini model the key can list, so a name worth trying can be found.
    let gemini_models: Vec<&String> = report
        .listed
        .iter()
        .filter(|m| m.starts_with("gemini"))
        .collect();
    let mut lines = vec!["The key is accepted.".to_string()];
    if missing.is_empty() {
        lines.push("Every configured model is in the provider's list.".to_string());
    } else {
        lines.push(format!(
            "Not in the provider's list: {}. (The list may leave out some newer models; the paid test below shows whether they work.)",
            missing.join(", ")
        ));
    }
    let usable: Vec<String> = data
        .gemini
        .text_alternatives
        .iter()
        .filter(|m| !report.alternatives_missing.contains(&m.model))
        .map(|m| m.model.clone())
        .collect();
    lines.push(if usable.is_empty() {
        "None of the other text models in the price file is in the provider's list.".to_string()
    } else {
        format!(
            "Other text models this key can list (choose with --text-model): {}.",
            usable.join(", ")
        )
    });
    if !report.alternatives_missing.is_empty() {
        lines.push(format!(
            "Other text models in the price file that are not in the list: {}.",
            report.alternatives_missing.join(", ")
        ));
    }
    lines.push(format!(
        "Gemini models the key can list: {}.",
        gemini_models
            .iter()
            .map(|m| m.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    ));
    if !spend {
        for line in &lines {
            eprintln!("{line}");
        }
        if json {
            print_json(&serde_json::json!({
                "key": "accepted",
                "models_not_listed": missing,
                "text_alternatives_listed": usable,
                "text_alternatives_not_listed": report.alternatives_missing,
                "gemini_models": gemini_models,
            }));
        } else {
            println!("{}", lines.join("\n"));
            println!(
                "Add --spend --approve {} to also try a picture, a recording and a transcription.",
                dollars_up(estimate)
            );
        }
        return Ok(());
    }

    let ffmpeg = ffmpeg()?;
    let work = std::env::temp_dir().join(format!("studio-smoke-{}", std::process::id()));
    std::fs::create_dir_all(&work).map_err(|e| Failure::Failed(e.to_string()))?;
    let result = smoke(&providers, &ffmpeg, &picture, &speech, &work).await;
    let _ = std::fs::remove_dir_all(&work);
    let steps = result?;
    let spent: Micros = steps.iter().map(|s| s.1).sum();
    if json {
        print_json(&serde_json::json!({
            "key": "accepted",
            "models_not_listed": missing,
            "steps": steps.iter().map(|(n, c, ms)| serde_json::json!({ "step": n, "cost": c, "ms": ms })).collect::<Vec<_>>(),
            "spent": spent,
        }));
    } else {
        for (name, cost, ms) in &steps {
            println!("{name}: ok ({cost}, {ms} ms)");
        }
        println!("Spent about {spent}.");
    }
    // The day's real spending record includes this.
    use topslate_jobs::DayLedger;
    let _ = topslate_jobs::FileLedger::at(topslate_jobs::FileLedger::default_path()).add(spent);
    Ok(())
}

async fn smoke(
    providers: &topslate_providers::Providers,
    ffmpeg: &topslate_media::Ffmpeg,
    picture: &ImageRequest,
    speech: &SpeechRequest,
    work: &std::path::Path,
) -> Result<Vec<(String, Micros, u128)>, Failure> {
    let failed = |step: &str, e: &dyn std::fmt::Display| {
        Failure::Failed(format!("The {step} step failed: {e}"))
    };
    let mut steps = Vec::new();

    let started = Instant::now();
    let image_file = work.join("picture");
    let record = providers
        .image
        .run(picture, &image_file)
        .await
        .map_err(|e| failed("picture", &e))?;
    let probe = ffmpeg
        .probe(&image_file)
        .map_err(|e| failed("picture", &e))?;
    if probe.kind != topslate_media::MediaKind::Still {
        return Err(failed("picture", &"the result is not a picture"));
    }
    steps.push((
        format!(
            "picture ({}×{})",
            probe.width.unwrap_or(0),
            probe.height.unwrap_or(0)
        ),
        record.cost,
        started.elapsed().as_millis(),
    ));

    let started = Instant::now();
    let voice_file = work.join("voice");
    let record = providers
        .speech
        .run(speech, &voice_file)
        .await
        .map_err(|e| failed("recording", &e))?;
    let probe = ffmpeg
        .probe(&voice_file)
        .map_err(|e| failed("recording", &e))?;
    let length = probe
        .duration
        .ok_or_else(|| failed("recording", &"the recording has no length"))?;
    steps.push((
        format!("recording ({} ms)", length.to_millis()),
        record.cost,
        started.elapsed().as_millis(),
    ));

    let started = Instant::now();
    let (cues, record) = providers
        .transcriber
        .run(&TranscribeRequest {
            audio: voice_file,
            length,
            language: None,
        })
        .await
        .map_err(|e| failed("transcription", &e))?;
    let words: Vec<&str> = cues.iter().map(|c| c.word.as_str()).collect();
    steps.push((
        format!("transcription ({} words: {})", cues.len(), words.join(" ")),
        record.cost,
        started.elapsed().as_millis(),
    ));
    Ok(steps)
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use topslate_providers::anthropic::Anthropic;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;

    fn slot_of(provider: KeyProvider, profile: Option<&str>) -> Result<Slot, Failure> {
        slot(provider, profile, &topslate_data::load().unwrap())
    }

    #[test]
    fn each_kind_of_key_has_its_own_place_in_the_keychain() {
        let gemini = slot_of(KeyProvider::Gemini, None).unwrap();
        assert_eq!(
            (
                gemini.label.as_str(),
                gemini.keychain_name.as_str(),
                gemini.command.as_str()
            ),
            ("Gemini", KEY_NAME, "topslate key set gemini")
        );
        let anthropic = slot_of(KeyProvider::Anthropic, None).unwrap();
        assert_eq!(
            (
                anthropic.label.as_str(),
                anthropic.keychain_name.as_str(),
                anthropic.command.as_str()
            ),
            (
                "Anthropic",
                "anthropic_api_key",
                "topslate key set anthropic"
            )
        );
        assert_ne!(gemini.keychain_name, anthropic.keychain_name);
    }

    #[test]
    fn a_text_service_key_needs_a_known_profile_that_has_one_and_only_that_kind_takes_a_profile() {
        let message = |r: Result<Slot, Failure>| match r {
            Err(Failure::Usage(m)) => m,
            other => panic!("expected a usage error, got {other:?}"),
        };
        // No profile named: the ones there are are listed.
        let none = message(slot_of(KeyProvider::OpenaiCompatible, None));
        assert!(
            none.contains("--profile") && none.contains("local"),
            "{none}"
        );
        // An unknown one.
        let unknown = message(slot_of(KeyProvider::OpenaiCompatible, Some("nowhere")));
        assert!(
            unknown.contains("nowhere") && unknown.contains("local"),
            "{unknown}"
        );
        // One on this computer needs no key.
        let local = message(slot_of(KeyProvider::OpenaiCompatible, Some("local")));
        assert!(local.contains("needs no key"), "{local}");
        // A profile means nothing for the others.
        for provider in [KeyProvider::Gemini, KeyProvider::Anthropic] {
            let given = message(slot_of(provider, Some("local")));
            assert!(given.contains("--profile"), "{given}");
        }
    }

    async fn client(listed: &[&str]) -> (MockServer, Anthropic) {
        let server = MockServer::start().await;
        let models: Vec<_> = listed.iter().map(|m| json!({"id": m})).collect();
        Mock::given(method("GET"))
            .and(path("/v1/models"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(json!({"data": models, "has_more": false, "last_id": null})),
            )
            .mount(&server)
            .await;
        let file = topslate_data::load().unwrap().anthropic;
        let client = Anthropic::new(
            file,
            None,
            Secret::new("test-key-test-key-test".into()),
            Some(server.uri().parse().unwrap()),
        )
        .unwrap();
        (server, client)
    }

    #[tokio::test]
    async fn a_free_check_of_an_anthropic_key_lists_what_it_can_use_and_what_is_missing() {
        let (_server, all) = client(&[
            "claude-sonnet-5-5",
            "claude-haiku-5-5",
            "claude-opus-5-5",
            "claude-other",
        ])
        .await;
        let report = anthropic_report(&all).await.unwrap();
        assert!(report.missing.is_empty());
        assert!(report.listed.contains(&"claude-other".to_string()));
        let (_server, some) = client(&["claude-sonnet-5-5"]).await;
        let report = anthropic_report(&some).await.unwrap();
        assert_eq!(report.missing, ["claude-haiku-5-5", "claude-opus-5-5"]);
    }

    #[tokio::test]
    async fn a_key_that_is_refused_is_said_to_be_refused_without_showing_it() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(401).set_body_json(json!({"type": "error", "error": {"type": "authentication_error", "message": "invalid x-api-key test-key-test-key-test"}})))
            .mount(&server)
            .await;
        let file = topslate_data::load().unwrap().anthropic;
        let client = Anthropic::new(
            file,
            None,
            Secret::new("test-key-test-key-test".into()),
            Some(server.uri().parse().unwrap()),
        )
        .unwrap();
        let error = anthropic_report(&client).await.unwrap_err().message();
        assert!(
            error.contains("not accepted") && !error.contains("test-key-test-key-test"),
            "{error}"
        );
    }
}
