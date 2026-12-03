//! Checking, before anything is spent, that the provider still lists the models this program uses.

use topslate_data::{IfUnavailable, ProviderFile, Substitution};
use topslate_providers::gemini::{Gemini, MissingModel};

use crate::args::Provider;
use crate::output::Failure;

/// What a person needs to read when a model has gone: which, what for, what the list offers, what to do.
fn explain(problems: &[MissingModel]) -> String {
    let mut text = String::new();
    for problem in problems {
        text.push_str(&format!(
            "The provider no longer lists the model `{}`, which this program uses for {}.\n",
            problem.name, problem.kind
        ));
        if problem.alternatives.is_empty() {
            text.push_str("  It lists nothing that could replace it.\n");
        } else if problem.kind == "text" {
            text.push_str(&format!(
                "  Models it lists that this program has a price for: {}. Choose one with --text-model {}, or let the program choose the nearest by price with --if-unavailable upgrade or --if-unavailable downgrade.\n",
                problem.alternatives.join(", "),
                problem.alternatives[0]
            ));
        } else {
            text.push_str(&format!(
                "  Models it lists that are like it: {}. A different model has a different price: put its name and price in data/providers/gemini.toml first.\n",
                problem.alternatives.join(", ")
            ));
        }
    }
    text.push_str("Nothing was spent. To practise without the provider, add --stand-in.");
    text
}

/// Stops with the names and the alternatives when the provider's list lacks a model this program
/// uses. The list is a free call. A provider that cannot be asked does not stop the run: the check
/// is a courtesy, and the run reports its own trouble.
///
/// With `--if-unavailable upgrade` or `downgrade`, a withdrawn text model is replaced by the nearest
/// one by price that the provider lists, and the replacement is returned so it can be told and
/// used. Only text models can be replaced this way: they are the only ones the data file holds
/// prices for in an order; a picture, voice, word-timing or music model that has gone still stops
/// the run.
pub(crate) async fn resolve_with(
    gemini: &Gemini,
    file: &ProviderFile,
    policy: IfUnavailable,
    own_pictures: bool,
    text_elsewhere: bool,
) -> Result<Vec<Substitution>, Failure> {
    let Ok(report) = gemini.model_report().await else {
        return Ok(Vec::new());
    };
    let mut problems = report.problems(file);
    // Pictures from a folder never call the picture model, so its going does not matter.
    if own_pictures {
        problems.retain(|p| p.kind != "pictures");
    }
    // The same for text that comes from another service.
    if text_elsewhere {
        problems.retain(|p| p.kind != "text");
    }
    if problems.is_empty() {
        return Ok(Vec::new());
    }
    if problems.iter().any(|p| p.kind != "text") || policy == IfUnavailable::Stop {
        return Err(Failure::Failed(explain(&problems)));
    }
    match file.substitute_text_model(&file.text.model, &report.listed, policy) {
        Ok(Some(substitution)) => Ok(vec![substitution]),
        Ok(None) => Ok(Vec::new()),
        Err(reason) => Err(Failure::Failed(format!("{reason}\nNothing was spent."))),
    }
}

/// The same check with the policy `stop`: a missing model is an error, never replaced.
pub(crate) async fn ensure_models_with(
    gemini: &Gemini,
    file: &ProviderFile,
) -> Result<(), Failure> {
    resolve_with(gemini, file, IfUnavailable::Stop, false, false)
        .await
        .map(|_| ())
}

/// What a person reads when something other than what they asked for is used.
pub(crate) fn describe(substitution: &Substitution) -> String {
    match substitution.prices {
        Some(((in_asked, out_asked), (in_used, out_used))) => format!(
            "Note: the text model `{}` is not offered, so `{}` is used instead (per million tokens: {} in and {} out instead of {} and {}).",
            substitution.asked, substitution.used, in_used, out_used, in_asked, out_asked
        ),
        None => format!(
            "Note: the picture size `{}` is not offered, so `{}` is used instead.",
            substitution.asked, substitution.used
        ),
    }
}

/// The policy chosen on the command line; `stop` when none was.
pub(crate) fn policy(provider: &Provider) -> IfUnavailable {
    provider
        .if_unavailable
        .map_or(IfUnavailable::Stop, IfUnavailable::from)
}

/// The check for a command that is about to spend: nothing to do for stand-ins or with no key
/// (the command says that itself). Returns the provider options to go on with, which name the
/// replacement text model when the policy chose one, and what was replaced; the notes are printed.
pub(crate) async fn resolve_models(
    provider: &Provider,
    own_pictures: bool,
) -> Result<(Provider, Vec<Substitution>), Failure> {
    let (provider, substitutions) = check(provider, own_pictures).await?;
    for substitution in &substitutions {
        eprintln!("{}", describe(substitution));
    }
    Ok((provider, substitutions))
}

/// As `resolve_models`, without printing.
pub(crate) async fn check(
    provider: &Provider,
    own_pictures: bool,
) -> Result<(Provider, Vec<Substitution>), Failure> {
    // Stand-ins call nothing, and an offline run asks the provider for nothing, not even its list.
    if provider.stand_in.is_some() || provider.offline {
        return Ok((provider.clone(), Vec::new()));
    }
    let Some(key) = super::key::load()? else {
        return Ok((provider.clone(), Vec::new()));
    };
    let data = super::data_for(provider)?;
    let gemini =
        Gemini::new(data.gemini.clone(), key, None).map_err(|e| Failure::Failed(e.to_string()))?;
    let substitutions = resolve_with(
        &gemini,
        &data.gemini,
        policy(provider),
        own_pictures,
        provider.text_provider.is_some(),
    )
    .await?;
    Ok((with_substitutions(provider, &substitutions), substitutions))
}

/// The provider options with the text model a substitution chose, so that the estimate and the run
/// both use its prices.
fn with_substitutions(provider: &Provider, substitutions: &[Substitution]) -> Provider {
    let mut chosen = provider.clone();
    if let Some(substitution) = substitutions.iter().find(|s| s.prices.is_some()) {
        chosen.text_model = Some(substitution.used.clone());
    }
    chosen
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use topslate_secrets::Secret;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;

    async fn gemini_listing(listed: &[&str]) -> (MockServer, Gemini, ProviderFile) {
        let server = MockServer::start().await;
        let models: Vec<_> = listed
            .iter()
            .map(|m| json!({ "name": format!("models/{m}") }))
            .collect();
        Mock::given(method("GET"))
            .and(path("/v1beta/models"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "models": models })))
            .mount(&server)
            .await;
        let file = topslate_data::load().unwrap().gemini;
        let gemini = Gemini::new(
            file.clone(),
            Secret::new("test-key-test-key-test".into()),
            Some(server.uri().parse().unwrap()),
        )
        .unwrap();
        (server, gemini, file)
    }

    const ALL: [&str; 5] = [
        "gemini-nano-banana-2.1",
        "gemini-3.8-flash-lite-tts",
        "gemini-3.5-transcribe",
        "lyria-3.5",
        "gemini-3.8-flash",
    ];

    #[tokio::test]
    async fn a_provider_that_lists_everything_lets_the_run_start() {
        let (_server, gemini, file) = gemini_listing(&ALL).await;
        ensure_models_with(&gemini, &file).await.unwrap();
    }

    #[tokio::test]
    async fn a_withdrawn_model_stops_the_run_with_its_name_and_what_could_replace_it() {
        let mut listed: Vec<&str> = ALL
            .into_iter()
            .filter(|m| *m != "gemini-3.8-flash-lite-tts")
            .collect();
        listed.extend(["gemini-3.8-flash-tts", "gemini-3.1-flash-tts-preview"]);
        let (_server, gemini, file) = gemini_listing(&listed).await;
        let error = ensure_models_with(&gemini, &file)
            .await
            .unwrap_err()
            .message();
        assert!(
            error.contains("gemini-3.8-flash-lite-tts") && error.contains("voices"),
            "{error}"
        );
        assert!(
            error.contains("gemini-3.8-flash-tts")
                && error.contains("gemini-3.1-flash-tts-preview"),
            "{error}"
        );
        assert!(
            error.contains("data/providers/gemini.toml") && error.contains("Nothing was spent"),
            "{error}"
        );
    }

    #[tokio::test]
    async fn a_withdrawn_text_model_points_at_the_text_model_option() {
        let mut listed: Vec<&str> = ALL
            .into_iter()
            .filter(|m| *m != "gemini-3.8-flash")
            .collect();
        listed.push("gemini-4-hydrogen");
        let (_server, gemini, file) = gemini_listing(&listed).await;
        let error = ensure_models_with(&gemini, &file)
            .await
            .unwrap_err()
            .message();
        assert!(
            error.contains("gemini-3.8-flash") && error.contains("--text-model gemini-4-hydrogen"),
            "{error}"
        );
    }

    /// Everything listed except the usual text model, plus the ones named.
    fn text_model_gone(also_listed: &[&'static str]) -> Vec<&'static str> {
        let mut listed: Vec<&str> = ALL
            .into_iter()
            .filter(|m| *m != "gemini-3.8-flash")
            .collect();
        listed.extend_from_slice(also_listed);
        listed
    }

    #[tokio::test]
    async fn a_withdrawn_text_model_is_replaced_when_the_policy_allows_it_and_the_price_effect_is_told()
     {
        let listed = text_model_gone(&["gemini-4-argon", "gemini-3.5-flash-lite"]);
        let (_server, gemini, file) = gemini_listing(&listed).await;
        let up = resolve_with(&gemini, &file, IfUnavailable::Upgrade, false, false)
            .await
            .unwrap();
        assert_eq!(up.len(), 1);
        assert_eq!(up[0].asked, "gemini-3.8-flash");
        assert_eq!(up[0].used, "gemini-4-argon");
        assert!(up[0].prices.is_some());
        let down = resolve_with(&gemini, &file, IfUnavailable::Downgrade, false, false)
            .await
            .unwrap();
        assert_eq!(down[0].used, "gemini-3.5-flash-lite");
        // Stop (the default) refuses, as before.
        let error = resolve_with(&gemini, &file, IfUnavailable::Stop, false, false)
            .await
            .unwrap_err()
            .message();
        assert!(
            error.contains("gemini-3.8-flash") && error.contains("--if-unavailable"),
            "{error}"
        );
    }

    #[tokio::test]
    async fn a_policy_does_not_replace_a_model_that_is_not_text_and_says_so_when_nothing_is_left() {
        // The voice model is withdrawn: a voice has no price list to place a stand-in in, so every policy refuses.
        let listed: Vec<&str> = ALL
            .into_iter()
            .filter(|m| *m != "gemini-3.8-flash-lite-tts")
            .collect();
        let (_server, gemini, file) = gemini_listing(&listed).await;
        for policy in [IfUnavailable::Upgrade, IfUnavailable::Downgrade] {
            let error = resolve_with(&gemini, &file, policy, false, false)
                .await
                .unwrap_err()
                .message();
            assert!(
                error.contains("gemini-3.8-flash-lite-tts") && error.contains("Nothing was spent"),
                "{error}"
            );
        }
        // Text withdrawn and nothing dearer or cheaper left: refused, not guessed.
        let listed = text_model_gone(&[]);
        let (_server, gemini, file) = gemini_listing(&listed).await;
        for policy in [IfUnavailable::Upgrade, IfUnavailable::Downgrade] {
            let error = resolve_with(&gemini, &file, policy, false, false)
                .await
                .unwrap_err()
                .message();
            assert!(
                error.contains("gemini-3.8-flash") && error.contains("Nothing was spent"),
                "{error}"
            );
        }
    }

    #[test]
    fn a_replacement_text_model_is_the_one_the_estimate_and_the_run_use() {
        let provider = Provider {
            stand_in: None,
            text_model: None,
            if_unavailable: Some(crate::args::IfUnavailableArg::Upgrade),
            text_provider: None,
            offline: false,
        };
        let file = topslate_data::load().unwrap().gemini;
        let listed = file.text_model_names();
        let none = vec![];
        assert!(with_substitutions(&provider, &none).text_model.is_none());
        let substitution = file.substitute_text_model(
            "gemini-3.1-pro-preview",
            &listed[..1],
            IfUnavailable::Upgrade,
        );
        // The usual model is listed alone, and the pro model is asked for: upgrade has nothing dearer.
        assert!(substitution.is_err());
        let substitution = file
            .substitute_text_model(
                "gemini-3.8-flash",
                &["gemini-4-argon".to_string()],
                IfUnavailable::Upgrade,
            )
            .unwrap()
            .unwrap();
        let chosen = with_substitutions(&provider, &[substitution]);
        assert_eq!(chosen.text_model.as_deref(), Some("gemini-4-argon"));
        // The chosen name is one the run accepts, and its price is the replacement's.
        let data = super::super::data_for(&chosen).unwrap();
        assert_eq!(data.gemini.text.model, "gemini-4-argon");
        assert!(data.gemini.text.price_out_per_million > file.text.price_out_per_million);
    }

    #[tokio::test]
    async fn a_withdrawn_picture_model_does_not_matter_when_the_pictures_are_the_creators_own() {
        let listed: Vec<&str> = ALL
            .into_iter()
            .filter(|m| *m != "gemini-nano-banana-2.1")
            .collect();
        let (_server, gemini, file) = gemini_listing(&listed).await;
        assert!(
            resolve_with(&gemini, &file, IfUnavailable::Stop, false, false)
                .await
                .is_err()
        );
        assert!(
            resolve_with(&gemini, &file, IfUnavailable::Stop, true, false)
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[tokio::test]
    async fn nothing_is_replaced_when_every_model_is_listed() {
        let (_server, gemini, file) = gemini_listing(&ALL).await;
        for policy in [
            IfUnavailable::Stop,
            IfUnavailable::Upgrade,
            IfUnavailable::Downgrade,
        ] {
            assert!(
                resolve_with(&gemini, &file, policy, false, false)
                    .await
                    .unwrap()
                    .is_empty()
            );
        }
    }

    #[tokio::test]
    async fn a_model_with_nothing_to_replace_it_says_so() {
        let listed: Vec<&str> = ALL.into_iter().filter(|m| *m != "lyria-3.5").collect();
        let (_server, gemini, file) = gemini_listing(&listed).await;
        let error = ensure_models_with(&gemini, &file)
            .await
            .unwrap_err()
            .message();
        assert!(
            error.contains("lyria-3.5") && error.contains("lists nothing"),
            "{error}"
        );
    }

    #[tokio::test]
    async fn a_provider_that_cannot_be_asked_does_not_block_the_run() {
        // The list is a courtesy check: a provider that is down or slow is not a reason to refuse.
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(503))
            .mount(&server)
            .await;
        let file = topslate_data::load().unwrap().gemini;
        let gemini = Gemini::new(
            file.clone(),
            Secret::new("test-key-test-key-test".into()),
            Some(server.uri().parse().unwrap()),
        )
        .unwrap();
        ensure_models_with(&gemini, &file).await.unwrap();
    }
}
