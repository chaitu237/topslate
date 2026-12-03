//! The recipe adapter (F5) against a fake server: a provider described as data is started, checked
//! and collected, and every safety rule is tried and holds: the closed host list, https only, size
//! and time limits, a result on another host refused, and the key only ever in its header.

use std::collections::BTreeMap;
use std::time::Duration;

use topslate_core::{Aspect, Micros};
use topslate_data::catalog::{Capability, Job, ModelEntry, PriceRule};
use topslate_data::recipe::parse_recipe;
use topslate_providers::recipe::RecipeMaker;
use topslate_providers::{MediaMaker, MediaRequest, Poll, ProviderError};
use topslate_secrets::Secret;
use wiremock::matchers::{body_string_contains, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const KEY: &str = "test-key-7d1f9c";

const RECIPE: &str = r#"
[provider]
id = "example"
name = "Example"
base_url = "https://api.example.com/"
result_hosts = ["cdn.example.com"]
auth = { header = "Authorization", scheme = "Bearer", key_name = "example_api_key" }

[model]
id = "example-video-1"
capability = "video"

[start]
method = "POST"
path = "v1/videos"
body = '{"prompt": "{{prompt}}", "duration": {{duration_seconds}}, "aspect_ratio": "{{aspect}}"}'
job_id = "$.id"

[poll]
path = "v1/videos/{{job_id}}"
every_seconds = 1
give_up_after_seconds = 60
state = "$.status"
ready = ["succeeded"]
failed = ["failed", "canceled"]
error = "$.error.message"

[result]
url = "$.output.video_url"

[limits]
reply_bytes = 4096
file_bytes = 1048576
request_seconds = 2
"#;

fn entry() -> ModelEntry {
    ModelEntry {
        provider: "example".into(),
        provider_name: "Example".into(),
        id: "example-video-1".into(),
        name: "Example Video 1".into(),
        capabilities: vec![Capability::Video],
        inputs: vec!["prompt".into()],
        job: Job::Async,
        read_on: "2026-11-18".into(),
        source: "https://example.com/pricing".into(),
        controls: Vec::new(),
        price: PriceRule::PerRequest {
            amount: Micros(350_000),
        },
    }
}

async fn maker(server: &MockServer) -> RecipeMaker {
    let recipe = parse_recipe("data/recipes/example.toml", RECIPE).unwrap();
    RecipeMaker::against_fake_server(recipe, Secret::new(KEY.into()), entry(), &server.uri())
        .unwrap()
}

fn request(prompt: &str) -> MediaRequest {
    MediaRequest {
        capability: Capability::Video,
        prompt: prompt.into(),
        inputs: BTreeMap::new(),
        choices: BTreeMap::from([("duration_seconds".to_string(), "5".to_string())]),
        aspect: Aspect::Landscape,
    }
}

fn no_key_anywhere(server_requests: &[wiremock::Request], text: &str) {
    for r in server_requests {
        assert!(
            !r.url.as_str().contains(KEY),
            "the key was in an address: {}",
            r.url
        );
    }
    assert!(!text.contains(KEY), "the key was in what we said: {text}");
}

#[tokio::test]
async fn a_job_is_started_checked_and_collected_with_the_key_only_in_its_header() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/videos"))
        .and(header("Authorization", format!("Bearer {KEY}").as_str()))
        // The person's words are put in as a JSON string, quotes and new lines escaped.
        .and(body_string_contains(r#""prompt": "Say \"chai\"\nat dawn""#))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"id": "abc123"})))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/videos/abc123"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(serde_json::json!({"status": "running"})),
        )
        .up_to_n_times(1)
        .with_priority(1)
        .mount(&server)
        .await;
    let file_url = format!("{}/files/v.mp4", server.uri());
    Mock::given(method("GET"))
        .and(path("/v1/videos/abc123"))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            serde_json::json!({"status": "succeeded", "output": {"video_url": file_url}}),
        ))
        .with_priority(2)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/files/v.mp4"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(b"not really a video".to_vec()))
        .mount(&server)
        .await;

    let m = maker(&server).await;
    assert_eq!(
        m.estimate(&request("x")).cost,
        Micros(350_000),
        "the price comes from the model entry"
    );
    let remote = m.submit(&request("Say \"chai\"\nat dawn")).await.unwrap();
    assert_eq!(remote, "abc123");
    assert_eq!(m.poll(&remote).await.unwrap(), Poll::Waiting);
    assert_eq!(m.poll(&remote).await.unwrap(), Poll::Ready);
    let tmp = tempfile::tempdir().unwrap();
    let out = tmp.path().join("v.mp4");
    let record = m.fetch(&remote, &out).await.unwrap();
    assert_eq!(std::fs::read(&out).unwrap(), b"not really a video");
    // The provider reports no cost; the job runner counts such a job at its estimate.
    assert_eq!(record.cost, Micros::ZERO);
    assert_eq!(record.provider, "example");
    no_key_anywhere(&server.received_requests().await.unwrap(), "");
}

#[tokio::test]
async fn a_job_id_that_could_walk_out_of_its_place_in_the_address_is_refused() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(serde_json::json!({"id": "../../admin?x=1"})),
        )
        .mount(&server)
        .await;
    // Nothing is ever asked about it: it is refused before it is kept or sent.
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200))
        .expect(0)
        .mount(&server)
        .await;
    let m = maker(&server).await;
    let err = m.submit(&request("a cup")).await.unwrap_err();
    assert!(err.to_string().contains("job id"), "{err}");
    // And a check with such an id, from anywhere, is refused too.
    assert!(m.poll("..").await.is_err());
}

#[tokio::test]
async fn a_failed_job_says_why_without_the_key_even_when_the_provider_repeats_it() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "status": "failed",
            "error": {"message": format!("bad request for key {KEY}")}
        })))
        .mount(&server)
        .await;
    let m = maker(&server).await;
    match m.poll("abc123").await.unwrap() {
        Poll::Failed(why) => {
            assert!(why.contains("bad request"), "{why}");
            no_key_anywhere(&[], &why);
        }
        other => panic!("{other:?}"),
    }
    // The same for a refusal of the start.
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(401).set_body_string(format!("key {KEY} is not valid")))
        .mount(&server)
        .await;
    let err = m.submit(&request("a cup")).await.unwrap_err();
    no_key_anywhere(&[], &err.to_string());
}

#[tokio::test]
async fn a_result_on_a_host_the_recipe_does_not_list_is_never_fetched() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "status": "succeeded",
            "output": {"video_url": "https://evil.example.net/v.mp4"}
        })))
        .mount(&server)
        .await;
    let m = maker(&server).await;
    let tmp = tempfile::tempdir().unwrap();
    let err = m
        .fetch("abc123", &tmp.path().join("v.mp4"))
        .await
        .unwrap_err();
    assert!(
        matches!(err, ProviderError::HostNotAllowed(ref h) if h == "evil.example.net"),
        "{err:?}"
    );
    assert!(!tmp.path().join("v.mp4").exists());
}

#[tokio::test]
async fn a_result_on_a_listed_host_but_not_https_is_refused() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "status": "succeeded",
            "output": {"video_url": "http://cdn.example.com/v.mp4"}
        })))
        .mount(&server)
        .await;
    let m = maker(&server).await;
    let tmp = tempfile::tempdir().unwrap();
    let err = m
        .fetch("abc123", &tmp.path().join("v.mp4"))
        .await
        .unwrap_err();
    assert!(err.to_string().contains("https"), "{err}");
}

#[tokio::test]
async fn a_reply_larger_than_the_limit_is_refused() {
    let server = MockServer::start().await;
    let huge = format!(r#"{{"id": "abc", "padding": "{}"}}"#, "x".repeat(10_000));
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_string(huge))
        .mount(&server)
        .await;
    let m = maker(&server).await;
    let err = m.submit(&request("a cup")).await.unwrap_err();
    assert!(err.to_string().contains("larger"), "{err}");
}

#[tokio::test]
async fn a_file_larger_than_the_limit_is_refused_and_not_kept() {
    let server = MockServer::start().await;
    let file_url = format!("{}/files/big.mp4", server.uri());
    Mock::given(method("GET"))
        .and(path("/v1/videos/abc123"))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            serde_json::json!({"status": "succeeded", "output": {"video_url": file_url}}),
        ))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/files/big.mp4"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![0_u8; 2 * 1_048_576]))
        .mount(&server)
        .await;
    let m = maker(&server).await;
    let tmp = tempfile::tempdir().unwrap();
    let out = tmp.path().join("big.mp4");
    let err = m.fetch("abc123", &out).await.unwrap_err();
    assert!(err.to_string().contains("larger"), "{err}");
    assert!(!out.exists(), "a cut-off file is not left behind");
}

#[tokio::test]
async fn a_reply_slower_than_the_limit_is_given_up() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(serde_json::json!({"id": "abc"}))
                .set_delay(Duration::from_secs(5)),
        )
        .mount(&server)
        .await;
    let m = maker(&server).await;
    let began = std::time::Instant::now();
    assert!(m.submit(&request("a cup")).await.is_err());
    assert!(
        began.elapsed() < Duration::from_secs(4),
        "gave up at the 2-second limit"
    );
}

#[tokio::test]
async fn a_reply_without_the_job_id_is_refused_in_words() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"job": "abc"})))
        .mount(&server)
        .await;
    let m = maker(&server).await;
    let err = m.submit(&request("a cup")).await.unwrap_err();
    assert!(err.to_string().contains("$.id"), "{err}");
}

#[test]
fn a_real_recipe_cannot_be_pointed_at_this_computer() {
    let recipe = parse_recipe("data/recipes/example.toml", RECIPE).unwrap();
    // Only the test constructor may use a fake server; it refuses anything but this computer.
    assert!(
        RecipeMaker::against_fake_server(
            recipe,
            Secret::new(KEY.into()),
            entry(),
            "https://api.example.com/"
        )
        .is_err()
    );
}
