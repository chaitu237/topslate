//! The OpenAI-compatible text client against a local fake server that replays the fixtures in
//! `tests/fixtures/openai` (see the README there: hand-written in the documented shape, not recorded
//! from a live server). Nothing here touches the network.

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Value, json};
use topslate_core::Micros;
use topslate_data::{Profile, TextModel};
use topslate_media::Ffmpeg;
use topslate_providers::openai::OpenAiCompatible;
use topslate_providers::{ProviderError, ResearchRequest, TextRequest, fake};
use topslate_secrets::Secret;
use wiremock::matchers::{body_partial_json, header, method, path};
use wiremock::{Match, Mock, MockServer, Request, ResponseTemplate};

const KEY: &str = "test-key-not-real";

fn fixture(name: &str) -> Value {
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/openai")
        .join(name);
    serde_json::from_str(
        &fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display())),
    )
    .unwrap()
}

/// A profile whose prices are easy to check: $2 in and $10 out per million tokens.
fn profile() -> Profile {
    let model = |name: &str| TextModel {
        model: name.to_string(),
        price_in_per_million: Micros(2_000_000),
        price_out_per_million: Micros(10_000_000),
        seconds: 30,
        requests_per_minute: 0,
        research_output_tokens: 6_000,
        script_output_tokens: 3_000,
    };
    Profile {
        name: "example".into(),
        base_url: "https://api.example.com/v1/".into(),
        key_name: Some("example_api_key".into()),
        read_on: "2026-01-01".into(),
        models: vec![model("m"), model("other")],
    }
}

fn client(server: &MockServer, key: Option<&str>) -> OpenAiCompatible {
    OpenAiCompatible::new(
        profile(),
        None,
        key.map(|k| Secret::new(k.to_string())),
        Some(format!("{}/v1/", server.uri()).parse().unwrap()),
    )
    .unwrap()
}

fn chat() -> wiremock::MockBuilder {
    Mock::given(method("POST")).and(path("/v1/chat/completions"))
}

struct NoHeader(&'static str);

impl Match for NoHeader {
    fn matches(&self, request: &Request) -> bool {
        !request.headers.contains_key(self.0)
    }
}

fn schema() -> Value {
    json!({
        "type": "object",
        "required": ["scenes"],
        "properties": { "scenes": { "type": "array", "items": { "type": "object", "required": ["title"], "properties": { "title": { "type": "string" } } } } }
    })
}

fn text_request() -> TextRequest {
    TextRequest {
        prompt: "Write the script for a short film about batteries.".into(),
        schema: schema(),
        prompt_version: "storyboard.v1".into(),
    }
}

fn research_request() -> ResearchRequest {
    ResearchRequest {
        topic: "Solid-state batteries".into(),
        thesis: "They change what a phone can do.".into(),
        prompt: "Research solid-state batteries and state findings.".into(),
        prompt_version: "research.v1".into(),
    }
}

#[tokio::test]
async fn a_structured_answer_is_asked_for_with_the_schema_and_costs_what_the_tokens_say() {
    let server = MockServer::start().await;
    chat()
        .and(header("authorization", format!("Bearer {KEY}").as_str()))
        .and(body_partial_json(json!({
            "model": "m",
            "messages": [{ "role": "user", "content": text_request().prompt }],
            "response_format": { "type": "json_schema", "json_schema": { "schema": schema() } },
            "stream": false,
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("chat_json.json")))
        .expect(1)
        .mount(&server)
        .await;
    let (value, record) = client(&server, Some(KEY))
        .text()
        .run(&text_request())
        .await
        .unwrap();
    assert_eq!(value["scenes"][1]["title"], "B");
    // 1200 tokens in at $2 and 800 out at $10 per million: 0.0024 + 0.008.
    assert_eq!(record.cost, Micros(10_400));
    assert_eq!(record.provider, "openai-compatible:example");
    assert_eq!(record.model, "m");
    assert_eq!(record.prompt_version, "storyboard.v1");
}

#[tokio::test]
async fn a_server_that_needs_no_key_is_sent_no_authorization_header() {
    let server = MockServer::start().await;
    chat()
        .and(NoHeader("authorization"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("chat_json.json")))
        .expect(1)
        .mount(&server)
        .await;
    client(&server, None)
        .text()
        .run(&text_request())
        .await
        .unwrap();
}

#[tokio::test]
async fn an_estimate_is_never_below_what_the_answer_cost() {
    let server = MockServer::start().await;
    let client = client(&server, None);
    // 49 characters of prompt: 13 tokens in, and the script is assumed to write 3000 tokens.
    let estimate = client.text().estimate(&text_request());
    assert_eq!(estimate.cost, Micros(26 + 30_000), "{estimate:?}");
    assert_eq!(estimate.seconds, 30);
    let research = client.researcher().estimate(&research_request());
    // 6000 research tokens out at $10 per million, plus 13 in; no search is billed.
    assert_eq!(research.cost, Micros(60_026));
}

#[tokio::test]
async fn an_answer_that_is_not_exactly_the_json_asked_for_is_not_repaired() {
    for content in [
        "```json\n{\"scenes\": []}\n```",
        "Sure! {\"scenes\": []}",
        "{\"scenes\": \"none\"}",
        "{\"title\": 1}",
        "",
    ] {
        let server = MockServer::start().await;
        let mut body = fixture("chat_json.json");
        body["choices"][0]["message"]["content"] = json!(content);
        chat()
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .mount(&server)
            .await;
        let error = client(&server, None)
            .text()
            .run(&text_request())
            .await
            .unwrap_err();
        assert!(
            matches!(error, ProviderError::BadResponse(_)),
            "{content}: {error:?}"
        );
        assert!(!error.retryable());
    }
}

#[tokio::test]
async fn a_cut_off_a_refusal_and_an_empty_answer_are_each_told_apart() {
    let cases = [
        ("chat_truncated.json", "cut off"),
        ("chat_refusal.json", "cannot help"),
        ("chat_no_choices.json", "no answer"),
    ];
    for (file, word) in cases {
        let server = MockServer::start().await;
        chat()
            .respond_with(ResponseTemplate::new(200).set_body_json(fixture(file)))
            .mount(&server)
            .await;
        let error = client(&server, None)
            .text()
            .run(&text_request())
            .await
            .unwrap_err();
        assert!(error.to_string().contains(word), "{file}: {error}");
        assert_eq!(
            matches!(error, ProviderError::Rejected(_)),
            file == "chat_refusal.json",
            "{file}: {error:?}"
        );
    }
}

#[tokio::test]
async fn the_services_errors_become_ours_and_the_key_is_never_in_a_message() {
    let cases: [(u16, &str, Option<u64>); 6] = [
        (401, "error_unauthorized.json", None),
        (429, "error_rate_limit.json", Some(7)),
        (429, "error_quota.json", None),
        (404, "error_no_model.json", None),
        (500, "error_rate_limit.json", None),
        (400, "error_no_model.json", None),
    ];
    let mut seen = Vec::new();
    for (status, file, retry) in cases {
        let server = MockServer::start().await;
        let mut response = ResponseTemplate::new(status).set_body_json(fixture(file));
        if let Some(seconds) = retry {
            response = response.insert_header("retry-after", seconds.to_string().as_str());
        }
        chat().respond_with(response).mount(&server).await;
        let error = client(&server, Some(KEY))
            .text()
            .run(&text_request())
            .await
            .unwrap_err();
        assert!(!error.to_string().contains(KEY), "{error}");
        seen.push(error);
    }
    assert_eq!(seen[0], ProviderError::Auth);
    assert_eq!(
        seen[1],
        ProviderError::RateLimited {
            retry_after: Some(Duration::from_secs(7))
        }
    );
    assert!(
        matches!(&seen[2], ProviderError::Rejected(m) if m.contains("quota")),
        "{:?}",
        seen[2]
    );
    assert!(
        matches!(&seen[3], ProviderError::BadRequest(m) if m.contains("not found")),
        "{:?}",
        seen[3]
    );
    assert!(
        matches!(seen[4], ProviderError::ServerBusy(_)),
        "{:?}",
        seen[4]
    );
    assert!(
        matches!(seen[5], ProviderError::BadRequest(_)),
        "{:?}",
        seen[5]
    );
    assert!(seen[4].retryable() && !seen[0].retryable());
}

#[tokio::test]
async fn a_web_page_a_redirect_and_a_dead_server_are_not_mistaken_for_answers() {
    let server = MockServer::start().await;
    chat()
        .respond_with(ResponseTemplate::new(200).set_body_string("<html>sign in</html>"))
        .mount(&server)
        .await;
    let error = client(&server, None)
        .text()
        .run(&text_request())
        .await
        .unwrap_err();
    assert!(matches!(error, ProviderError::BadResponse(m) if m.contains("other than JSON")));

    // A redirect is not followed: the key must never be sent to another address.
    let elsewhere = MockServer::start().await;
    Mock::given(wiremock::matchers::any())
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("chat_json.json")))
        .expect(0)
        .mount(&elsewhere)
        .await;
    let server = MockServer::start().await;
    chat()
        .respond_with(ResponseTemplate::new(307).insert_header(
            "location",
            format!("{}/v1/chat/completions", elsewhere.uri()).as_str(),
        ))
        .mount(&server)
        .await;
    let error = client(&server, Some(KEY))
        .text()
        .run(&text_request())
        .await
        .unwrap_err();
    assert!(matches!(error, ProviderError::BadResponse(m) if m.contains("redirect")));

    // Nothing is listening: a network error, which is worth trying again, and it names the address.
    let dead = {
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        format!("http://127.0.0.1:{port}")
    };
    let client = OpenAiCompatible::new(
        profile(),
        None,
        None,
        Some(format!("{dead}/v1/").parse().unwrap()),
    )
    .unwrap();
    let error = client.text().run(&text_request()).await.unwrap_err();
    assert!(error.retryable(), "{error:?}");
}

#[tokio::test]
async fn research_has_no_sources_because_this_kind_of_service_does_not_search() {
    let server = MockServer::start().await;
    chat()
        .and(body_partial_json(json!({ "model": "m" })))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("chat_research.json")))
        .mount(&server)
        .await;
    let (research, record) = client(&server, None)
        .researcher()
        .run(&research_request())
        .await
        .unwrap();
    let texts: Vec<&str> = research.claims.iter().map(|c| c.text.as_str()).collect();
    assert_eq!(
        texts,
        [
            "A solid separator must be thinner than thirty micrometres.",
            "Stack pressure keeps the layers in contact.",
            "Dry rooms keep moisture out of the cells."
        ]
    );
    assert!(research.claims.iter().all(|c| c.sources.is_empty()));
    assert_eq!(research.summary, texts[0]);
    // 500 in and 3000 out: 0.001 + 0.03, and no search is billed.
    assert_eq!(record.cost, Micros(31_000));
}

#[tokio::test]
async fn the_model_is_chosen_by_name_and_an_unknown_one_lists_what_there_is() {
    let server = MockServer::start().await;
    let base = Some(format!("{}/v1/", server.uri()).parse().unwrap());
    chat()
        .and(body_partial_json(json!({ "model": "other" })))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("chat_json.json")))
        .expect(1)
        .mount(&server)
        .await;
    let chosen = OpenAiCompatible::new(profile(), Some("other"), None, base.clone()).unwrap();
    assert_eq!(chosen.model_name(), "other");
    chosen.text().run(&text_request()).await.unwrap();
    let error = OpenAiCompatible::new(profile(), Some("nope"), None, base)
        .err()
        .unwrap()
        .to_string();
    assert!(
        error.contains("nope") && error.contains("m, other"),
        "{error}"
    );
}

#[tokio::test]
async fn an_address_that_could_leak_the_key_is_refused_even_when_given_by_hand() {
    for bad in [
        "http://example.com/v1/",
        "https://user:pw@example.com/v1/",
        "http://localhost.evil.com/",
    ] {
        let error = OpenAiCompatible::new(profile(), None, None, Some(bad.parse().unwrap()))
            .err()
            .unwrap();
        assert!(
            matches!(error, ProviderError::BadRequest(_)),
            "{bad}: {error:?}"
        );
    }
}

#[tokio::test]
async fn a_key_is_not_sent_to_an_address_other_than_the_profiles_or_this_computers() {
    let key = Some(Secret::new(KEY.to_string()));
    let elsewhere = OpenAiCompatible::new(
        profile(),
        None,
        key,
        Some("https://other.example.org/v1/".parse().unwrap()),
    );
    assert!(
        matches!(elsewhere, Err(ProviderError::BadRequest(m)) if m.contains("key would not be sent")),
    );
    // The profile's own host, and this computer, are fine; so is another host when there is no key.
    let key = || Some(Secret::new(KEY.to_string()));
    assert!(
        OpenAiCompatible::new(
            profile(),
            None,
            key(),
            Some("https://api.example.com/other/".parse().unwrap())
        )
        .is_ok()
    );
    assert!(
        OpenAiCompatible::new(
            profile(),
            None,
            key(),
            Some("http://127.0.0.1:9/v1/".parse().unwrap())
        )
        .is_ok()
    );
    assert!(
        OpenAiCompatible::new(
            profile(),
            None,
            None,
            Some("https://other.example.org/v1/".parse().unwrap())
        )
        .is_ok()
    );
}

#[tokio::test]
async fn only_text_and_research_change_when_it_is_applied_to_a_set_of_providers() {
    let ffmpeg = Ffmpeg::locate()
        .unwrap_or_else(|e| panic!("{e}. Build it with: bash tools/ffmpeg/build.sh"));
    let server = MockServer::start().await;
    let base = fake::providers(&ffmpeg);
    let providers = client(&server, None).apply(base.clone());
    assert_eq!(providers.name, base.name);
    assert_eq!(providers.models.image, base.models.image);
    assert_eq!(providers.models.speech, base.models.speech);
    assert_eq!(providers.models.music, base.models.music);
    assert_eq!(providers.models.text, "example/m");
    assert_eq!(providers.models.research, "example/m");
}
