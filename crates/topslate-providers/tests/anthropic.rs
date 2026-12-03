//! The Anthropic client against a local fake server. Nothing here touches the network.

use std::time::Duration;

use serde_json::{Value, json};
use topslate_core::Micros;
use topslate_providers::ProviderError;
use topslate_providers::anthropic::Anthropic;
use topslate_secrets::Secret;
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Match, Mock, MockServer, Request, ResponseTemplate};

const KEY: &str = "test-key-not-real";

fn client(server: &MockServer) -> Anthropic {
    let file = topslate_data::load().unwrap().anthropic;
    Anthropic::new(
        file,
        None,
        Secret::new(KEY.to_string()),
        Some(server.uri().parse().unwrap()),
    )
    .unwrap()
}

struct NoHeader(&'static str);

impl Match for NoHeader {
    fn matches(&self, request: &Request) -> bool {
        !request.headers.contains_key(self.0)
    }
}

fn ok() -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(
        json!({"type": "message", "content": [], "usage": {"input_tokens": 1, "output_tokens": 1}}),
    )
}

fn error(status: u16, kind: &str, message: &str) -> ResponseTemplate {
    ResponseTemplate::new(status).set_body_json(json!({"type": "error", "error": {"type": kind, "message": message}, "request_id": "req_1"}))
}

async fn call(server: &MockServer) -> Result<Value, ProviderError> {
    client(server)
        .messages_json(&json!({"model": "m"}), Duration::from_secs(5))
        .await
}

#[tokio::test]
async fn a_request_carries_the_key_and_the_version_in_headers_and_no_other_credential() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/messages"))
        .and(header("x-api-key", KEY))
        .and(header("anthropic-version", "2026-10-21"))
        .and(NoHeader("authorization"))
        .respond_with(ok())
        .expect(1)
        .mount(&server)
        .await;
    call(&server).await.unwrap();
}

#[tokio::test]
async fn the_models_in_the_data_file_are_known_with_their_limit_and_prices() {
    let server = MockServer::start().await;
    let c = client(&server);
    assert_eq!(c.model_name(), "claude-sonnet-5-5");
    assert_eq!(c.max_tokens(), 8192);
    assert_eq!(
        c.configured_models(),
        ["claude-sonnet-5-5", "claude-haiku-5-5", "claude-opus-5-5"]
    );
    // $2 in and $10 out per million: 1000 in and 100 out cost 0.002 + 0.001.
    assert_eq!(c.cost_of(1000, 100), Micros(3_000));
    // A model of the file can be chosen by name; another is refused with the list.
    let file = topslate_data::load().unwrap().anthropic;
    let haiku = Anthropic::new(
        file.clone(),
        Some("claude-haiku-5-5"),
        Secret::new(KEY.into()),
        Some(server.uri().parse().unwrap()),
    )
    .unwrap();
    assert_eq!(haiku.model_name(), "claude-haiku-5-5");
    let error = Anthropic::new(file, Some("nope"), Secret::new(KEY.into()), None)
        .err()
        .unwrap()
        .to_string();
    assert!(
        error.contains("nope") && error.contains("claude-sonnet-5-5"),
        "{error}"
    );
}

#[tokio::test]
async fn the_services_errors_become_ours_and_the_key_is_never_in_a_message() {
    let cases: Vec<(ResponseTemplate, &str)> = vec![
        (
            error(
                401,
                "authentication_error",
                "invalid x-api-key test-key-not-real",
            ),
            "Auth",
        ),
        (error(403, "permission_error", "not allowed"), "Auth"),
        (
            error(429, "rate_limit_error", "slow down").insert_header("retry-after", "7"),
            "RateLimited",
        ),
        (error(529, "overloaded_error", "overloaded"), "ServerBusy"),
        (error(500, "api_error", "internal"), "ServerBusy"),
        (error(504, "timeout_error", "too slow"), "ServerBusy"),
        (
            error(400, "invalid_request_error", "tools.0.input_schema: bad"),
            "BadRequest",
        ),
        (error(413, "request_too_large", "too big"), "BadRequest"),
        (error(402, "billing_error", "add credit"), "BadRequest"),
        (error(404, "not_found_error", "no such model"), "BadRequest"),
    ];
    for (response, kind) in cases {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/messages"))
            .respond_with(response)
            .mount(&server)
            .await;
        let result = call(&server).await.unwrap_err();
        let text = format!("{result:?} {result}");
        assert!(!text.contains(KEY), "{text}");
        assert!(text.contains(kind), "{kind}: {text}");
        assert_eq!(
            result.retryable(),
            matches!(kind, "RateLimited" | "ServerBusy"),
            "{kind}"
        );
        if kind == "RateLimited" {
            assert_eq!(
                result,
                ProviderError::RateLimited {
                    retry_after: Some(Duration::from_secs(7))
                }
            );
        }
    }
}

#[tokio::test]
async fn a_web_page_a_redirect_and_a_dead_server_are_not_mistaken_for_answers() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_string("<html>sign in</html>"))
        .mount(&server)
        .await;
    assert!(
        matches!(call(&server).await.unwrap_err(), ProviderError::BadResponse(m) if m.contains("other than JSON"))
    );

    let elsewhere = MockServer::start().await;
    Mock::given(wiremock::matchers::any())
        .respond_with(ok())
        .expect(0)
        .mount(&elsewhere)
        .await;
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(307).insert_header(
            "location",
            format!("{}/v1/messages", elsewhere.uri()).as_str(),
        ))
        .mount(&server)
        .await;
    assert!(
        matches!(call(&server).await.unwrap_err(), ProviderError::BadResponse(m) if m.contains("redirect"))
    );

    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let file = topslate_data::load().unwrap().anthropic;
    let dead = Anthropic::new(
        file,
        None,
        Secret::new(KEY.into()),
        Some(format!("http://127.0.0.1:{port}/").parse().unwrap()),
    )
    .unwrap();
    let error = dead
        .messages_json(&json!({}), Duration::from_secs(5))
        .await
        .unwrap_err();
    assert!(error.retryable(), "{error:?}");
}

#[tokio::test]
async fn the_key_is_only_sent_to_the_data_files_host_or_this_computer() {
    let file = topslate_data::load().unwrap().anthropic;
    let elsewhere = Anthropic::new(
        file.clone(),
        None,
        Secret::new(KEY.into()),
        Some("https://other.example.org/".parse().unwrap()),
    );
    assert!(
        matches!(elsewhere, Err(ProviderError::BadRequest(m)) if m.contains("key would not be sent"))
    );
    assert!(
        Anthropic::new(
            file.clone(),
            None,
            Secret::new(KEY.into()),
            Some("https://api.anthropic.com/".parse().unwrap())
        )
        .is_ok()
    );
    assert!(
        Anthropic::new(
            file.clone(),
            None,
            Secret::new(KEY.into()),
            Some("http://127.0.0.1:9/".parse().unwrap())
        )
        .is_ok()
    );
    assert!(
        Anthropic::new(
            file,
            None,
            Secret::new(KEY.into()),
            Some("http://example.com/".parse().unwrap())
        )
        .is_err()
    );
}

#[tokio::test]
async fn the_model_list_is_read_page_by_page_and_costs_nothing() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/models"))
        .and(header("x-api-key", KEY))
        .and(NoHeader("authorization"))
        .and(query_param("after_id", "claude-haiku-5-5"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data": [{"id": "claude-opus-5-5"}], "has_more": false, "last_id": "claude-opus-5-5"})))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/models"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data": [{"id": "claude-sonnet-5-5"}, {"id": "claude-haiku-5-5"}], "has_more": true, "last_id": "claude-haiku-5-5"})))
        .mount(&server)
        .await;
    let listed = client(&server).list_models().await.unwrap();
    assert_eq!(
        listed,
        ["claude-sonnet-5-5", "claude-haiku-5-5", "claude-opus-5-5"]
    );
}
