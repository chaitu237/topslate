//! The Gemini client against a local fake server that replays the fixtures
//! taken from Google's documentation. Nothing here touches the network.

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use base64::Engine as _;
use serde_json::{Value, json};
use topslate_core::{Aspect, Flicks, Micros};
use topslate_media::{Ffmpeg, MediaKind};
use topslate_providers::gemini::Gemini;
use topslate_providers::{
    ImageRequest, ImageSize, MusicRequest, ProviderError, Providers, ResearchRequest,
    SpeechRequest, TextRequest, TranscribeRequest,
};
use topslate_secrets::Secret;
use wiremock::matchers::{body_json, header, method, path, query_param};
use wiremock::{Match, Mock, MockServer, Request, ResponseTemplate};

const KEY: &str = "test-key-not-real";

fn ffmpeg() -> Ffmpeg {
    Ffmpeg::locate().unwrap_or_else(|e| panic!("{e}. Build it with: bash tools/ffmpeg/build.sh"))
}

fn fixture(name: &str) -> Value {
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/gemini")
        .join(name);
    serde_json::from_str(
        &fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display())),
    )
    .unwrap()
}

fn decoded(response: &Value, block: &str) -> Vec<u8> {
    let data = response["steps"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| s["content"].as_array().cloned().unwrap_or_default())
        .find(|c| c["type"] == block)
        .unwrap()["data"]
        .as_str()
        .unwrap()
        .to_string();
    base64::engine::general_purpose::STANDARD
        .decode(data)
        .unwrap()
}

fn client_for(server: &MockServer) -> (Gemini, Providers) {
    let file = topslate_data::load().unwrap().gemini;
    let gemini = Gemini::new(
        file,
        Secret::new(KEY.to_string()),
        Some(server.uri().parse().unwrap()),
    )
    .unwrap();
    let providers = gemini.clone().providers();
    (gemini, providers)
}

/// Matches a request that does not carry the named header.
struct NoHeader(&'static str);

impl Match for NoHeader {
    fn matches(&self, request: &Request) -> bool {
        !request.headers.contains_key(self.0)
    }
}

fn interactions() -> wiremock::MockBuilder {
    Mock::given(method("POST")).and(path("/v1beta/interactions"))
}

fn image_request() -> ImageRequest {
    ImageRequest {
        prompt: "A dry-room laboratory, ceramic separators on a bench, natural light.".into(),
        aspect: Aspect::Landscape,
        size: ImageSize::K2,
        prompt_version: "image.v1".into(),
    }
}

#[tokio::test]
async fn an_image_call_sends_the_documented_request_and_writes_the_picture() {
    let server = MockServer::start().await;
    let response = fixture("image_response.json");
    interactions()
        .and(header("x-goog-api-key", KEY))
        .and(header("api-revision", "2026-05-20"))
        .and(body_json(fixture("image_request.json")))
        .respond_with(ResponseTemplate::new(200).set_body_json(&response))
        .expect(1)
        .mount(&server)
        .await;
    let (_, providers) = client_for(&server);
    let tmp = tempfile::tempdir().unwrap();
    let out = tmp.path().join("picture");
    let record = providers.image.run(&image_request(), &out).await.unwrap();
    assert_eq!(fs::read(&out).unwrap(), decoded(&response, "image"));
    assert_eq!(record.cost, Micros(50_400));
    assert_eq!(
        (record.provider.as_str(), record.model.as_str()),
        ("gemini", "gemini-nano-banana-2.1")
    );
    assert_eq!(record.prompt_version, "image.v1");
    assert_eq!(ffmpeg().probe(&out).unwrap().kind, MediaKind::Still);

    // Vertical and the other sizes use the documented spellings.
    let tall = ImageRequest {
        aspect: Aspect::Vertical,
        size: ImageSize::K1,
        ..image_request()
    };
    let mut expected = fixture("image_request.json");
    expected["response_format"]["aspect_ratio"] = json!("9:16");
    expected["response_format"]["image_size"] = json!("1K");
    let server = MockServer::start().await;
    interactions()
        .and(body_json(expected))
        .respond_with(ResponseTemplate::new(200).set_body_json(&response))
        .expect(1)
        .mount(&server)
        .await;
    let (_, providers) = client_for(&server);
    providers
        .image
        .run(&tall, &tmp.path().join("tall"))
        .await
        .unwrap();
}

#[tokio::test]
async fn speech_writes_a_wav_the_helper_can_probe() {
    let server = MockServer::start().await;
    let response = fixture("speech_response.json");
    interactions()
        .and(header("x-goog-api-key", KEY))
        .and(NoHeader("api-revision"))
        .and(body_json(fixture("speech_request.json")))
        .respond_with(ResponseTemplate::new(200).set_body_json(&response))
        .expect(1)
        .mount(&server)
        .await;
    let (_, providers) = client_for(&server);
    let tmp = tempfile::tempdir().unwrap();
    let out = tmp.path().join("voice");
    let request = SpeechRequest {
        text: "Inside a sub-zero dry-room lab, engineers stack ceramic separators.".into(),
        voice: "Kore".into(),
        language: None,
        prompt_version: "speech.v1".into(),
    };
    let record = providers.speech.run(&request, &out).await.unwrap();
    let probe = ffmpeg().probe(&out).unwrap();
    assert_eq!(probe.kind, MediaKind::Audio);
    assert_eq!(probe.sample_rate, Some(24_000));
    assert_eq!(record.model, "gemini-3.8-flash-lite-tts");
    assert!(record.cost > Micros::ZERO);
}

#[tokio::test]
async fn transcription_maps_word_offsets_to_cues() {
    let server = MockServer::start().await;
    let request_fixture = fixture("transcribe_request.json");
    interactions()
        .and(NoHeader("api-revision"))
        .and(body_json(request_fixture.clone()))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("transcribe_response.json")))
        .expect(1)
        .mount(&server)
        .await;
    let (_, providers) = client_for(&server);
    let tmp = tempfile::tempdir().unwrap();
    let audio = tmp.path().join("voice");
    fs::write(
        &audio,
        decoded(
            &json!({ "steps": [{ "content": request_fixture["input"] }] }),
            "audio",
        ),
    )
    .unwrap();
    let request = TranscribeRequest {
        audio,
        length: Flicks::from_millis(200),
        language: Some("en".into()),
    };
    let (cues, record) = providers.transcriber.run(&request).await.unwrap();
    let got: Vec<(&str, i64, i64)> = cues
        .iter()
        .map(|c| (c.word.as_str(), c.start.to_millis(), c.end.to_millis()))
        .collect();
    assert_eq!(got, [("Hello", 100, 400), ("world", 500, 800)]);
    assert_eq!(
        cues[0].start,
        Flicks::from_millis(100),
        "exact, not rounded through a float"
    );
    assert_eq!(record.cost, Micros(5_000));
}

#[tokio::test]
async fn music_writes_the_track() {
    let server = MockServer::start().await;
    let response = fixture("music_response.json");
    interactions()
        .and(header("api-revision", "2026-05-20"))
        .and(body_json(fixture("music_request.json")))
        .respond_with(ResponseTemplate::new(200).set_body_json(&response))
        .expect(1)
        .mount(&server)
        .await;
    let (_, providers) = client_for(&server);
    let tmp = tempfile::tempdir().unwrap();
    let out = tmp.path().join("music");
    let request = MusicRequest {
        prompt: fixture("music_request.json")["input"]
            .as_str()
            .unwrap()
            .to_string(),
        prompt_version: "music.v1".into(),
    };
    let record = providers.music.run(&request, &out).await.unwrap();
    assert_eq!(fs::read(&out).unwrap(), decoded(&response, "audio"));
    assert_eq!(ffmpeg().probe(&out).unwrap().kind, MediaKind::Audio);
    assert_eq!(record.cost, Micros(80_000));
}

async fn answer_with(
    status: u16,
    body: Value,
    headers: &[(&str, &str)],
) -> (MockServer, Result<(), ProviderError>) {
    let server = MockServer::start().await;
    let mut template = ResponseTemplate::new(status).set_body_json(body);
    for (name, value) in headers {
        template = template.insert_header(*name, *value);
    }
    interactions().respond_with(template).mount(&server).await;
    let (_, providers) = client_for(&server);
    let tmp = tempfile::tempdir().unwrap();
    let result = providers
        .image
        .run(&image_request(), &tmp.path().join("p"))
        .await
        .map(|_| ());
    (server, result)
}

#[tokio::test]
async fn slow_down_carries_the_wait_time() {
    let (_s, result) = answer_with(429, fixture("error_429.json"), &[("Retry-After", "7")]).await;
    assert_eq!(
        result,
        Err(ProviderError::RateLimited {
            retry_after: Some(Duration::from_secs(7))
        })
    );
    let (_s, result) = answer_with(429, fixture("error_429.json"), &[]).await;
    assert_eq!(
        result,
        Err(ProviderError::RateLimited { retry_after: None })
    );
    // A daily quota is a refusal: waiting seconds cannot help.
    let (_s, result) = answer_with(429, fixture("error_quota.json"), &[]).await;
    assert!(
        matches!(result, Err(ProviderError::Rejected(_))),
        "{result:?}"
    );
}

#[tokio::test]
async fn a_refusal_is_rejected_and_not_retried() {
    let (_s, result) = answer_with(400, fixture("error_refused.json"), &[]).await;
    match result {
        Err(error @ ProviderError::Rejected(_)) => assert!(!error.retryable()),
        other => panic!("{other:?}"),
    }
    // The same refusal arriving inside a 200 answer.
    let failed = json!({ "id": "x", "status": "failed", "steps": [], "error": fixture("error_refused.json")["error"] });
    let (_s, result) = answer_with(200, failed, &[]).await;
    assert!(
        matches!(result, Err(ProviderError::Rejected(_))),
        "{result:?}"
    );
}

#[tokio::test]
async fn http_statuses_map_to_the_documented_errors() {
    let body = |code: &str| json!({ "error": { "code": code, "message": "text" } });
    type Case = (u16, &'static str, fn(&ProviderError) -> bool);
    let cases: [Case; 9] = [
        (400, "invalid_request", |e| {
            matches!(e, ProviderError::BadRequest(_))
        }),
        (401, "authentication", |e| matches!(e, ProviderError::Auth)),
        (403, "permission_denied", |e| {
            matches!(e, ProviderError::Auth)
        }),
        (
            402,
            "payment_required",
            |e| matches!(e, ProviderError::BadRequest(m) if m.contains("credit")),
        ),
        (
            404,
            "model_not_found",
            |e| matches!(e, ProviderError::BadRequest(m) if m.contains("model")),
        ),
        (409, "aborted", |e| {
            matches!(e, ProviderError::ServerBusy(_))
        }),
        (500, "api_error", |e| {
            matches!(e, ProviderError::ServerBusy(_))
        }),
        (503, "service_unavailable", |e| {
            matches!(e, ProviderError::ServerBusy(_))
        }),
        (501, "unimplemented", |e| {
            matches!(e, ProviderError::Unsupported(_))
        }),
    ];
    for (status, code, check) in cases {
        let (_s, result) = answer_with(status, body(code), &[]).await;
        let error = result.unwrap_err();
        assert!(check(&error), "{status} {code}: {error:?}");
    }
}

#[tokio::test]
async fn a_bad_key_is_auth_and_the_key_is_never_in_an_error() {
    let (_s, result) = answer_with(401, fixture("error_401.json"), &[]).await;
    assert_eq!(result, Err(ProviderError::Auth));
    // A server that echoes the key back in its message does not get it into ours.
    let echo = json!({ "error": { "code": "invalid_request", "message": format!("bad request for key {KEY}") } });
    let (_s, result) = answer_with(400, echo, &[]).await;
    let text = result.unwrap_err().to_string();
    assert!(!text.contains(KEY) && text.contains("[redacted]"), "{text}");
}

#[tokio::test]
async fn a_web_page_an_empty_body_or_a_missing_picture_is_a_bad_response() {
    let tmp = tempfile::tempdir().unwrap();
    let bad = |template: ResponseTemplate| {
        let dir = tmp.path().to_path_buf();
        async move {
            let server = MockServer::start().await;
            interactions().respond_with(template).mount(&server).await;
            let (_, providers) = client_for(&server);
            providers.image.run(&image_request(), &dir.join("p")).await
        }
    };
    for template in [
        ResponseTemplate::new(200).set_body_string("<html><body>Service unavailable</body></html>"),
        ResponseTemplate::new(200).set_body_string(""),
        ResponseTemplate::new(200).set_body_json(json!({ "id": "x", "status": "completed", "steps": [] })),
        ResponseTemplate::new(200).set_body_json(json!({ "status": "completed", "steps": [{ "type": "model_output", "content": [{ "type": "text", "text": "no picture" }] }] })),
        ResponseTemplate::new(200).set_body_json(json!({ "status": "completed", "steps": [{ "type": "model_output", "content": [{ "type": "image", "mime_type": "image/jpeg", "data": "***not base64***" }] }] })),
        ResponseTemplate::new(200).set_body_json(json!({ "status": "completed", "steps": [{ "type": "model_output", "content": [{ "type": "image", "mime_type": "image/jpeg", "data": "" }] }] })),
        ResponseTemplate::new(200).set_body_json(json!({ "status": "incomplete", "steps": [] })),
        // An error page that still has the right status.
        ResponseTemplate::new(502).set_body_string("<html>Bad gateway</html>"),
    ] {
        let result = bad(template).await;
        assert!(
            matches!(result, Err(ProviderError::BadResponse(_) | ProviderError::ServerBusy(_))),
            "{result:?}"
        );
    }
    assert!(
        fs::read_dir(tmp.path()).unwrap().next().is_none(),
        "nothing is written for a bad answer"
    );
}

#[tokio::test]
async fn a_redirect_is_not_followed() {
    let elsewhere = MockServer::start().await;
    Mock::given(wiremock::matchers::any())
        .respond_with(ResponseTemplate::new(200))
        .expect(0)
        .mount(&elsewhere)
        .await;
    let server = MockServer::start().await;
    interactions()
        .respond_with(
            ResponseTemplate::new(302)
                .insert_header("Location", format!("{}/steal", elsewhere.uri())),
        )
        .mount(&server)
        .await;
    let (_, providers) = client_for(&server);
    let tmp = tempfile::tempdir().unwrap();
    let result = providers
        .image
        .run(&image_request(), &tmp.path().join("p"))
        .await;
    assert!(
        matches!(result, Err(ProviderError::BadResponse(_))),
        "{result:?}"
    );
    assert!(
        elsewhere.received_requests().await.unwrap().is_empty(),
        "the key must never reach another host"
    );
}

#[tokio::test]
async fn a_link_to_a_host_outside_the_provider_file_is_refused() {
    let linked = json!({ "status": "completed", "steps": [{ "type": "model_output", "content": [
        { "type": "image", "mime_type": "image/jpeg", "uri": "https://evil.example/picture.jpg" }] }] });
    let (_s, result) = answer_with(200, linked, &[]).await;
    assert_eq!(
        result,
        Err(ProviderError::HostNotAllowed("evil.example".into()))
    );
}

#[tokio::test]
async fn missing_models_are_named() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1beta/models"))
        .and(header("x-goog-api-key", KEY))
        .and(query_param("pageSize", "1000"))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("models.json")))
        .expect(1)
        .mount(&server)
        .await;
    let (gemini, _) = client_for(&server);
    assert_eq!(gemini.missing_models().await.unwrap(), ["lyria-3.5"]);
}

#[tokio::test]
async fn models_are_listed_across_pages() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1beta/models"))
        .and(query_param("pageToken", "page2"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "models": [{ "name": "models/lyria-3.5" }] })),
        )
        .mount(&server)
        .await;
    let first = json!({ "models": fixture("models.json")["models"], "nextPageToken": "page2" });
    Mock::given(method("GET"))
        .and(path("/v1beta/models"))
        .respond_with(ResponseTemplate::new(200).set_body_json(first))
        .mount(&server)
        .await;
    let (gemini, _) = client_for(&server);
    assert_eq!(gemini.missing_models().await.unwrap(), Vec::<String>::new());
}

#[tokio::test]
async fn audio_over_thirty_minutes_is_refused_without_a_call() {
    let server = MockServer::start().await;
    let (_, providers) = client_for(&server);
    let tmp = tempfile::tempdir().unwrap();
    let audio = tmp.path().join("long");
    fs::write(&audio, b"RIFF....WAVE").unwrap();
    let request = TranscribeRequest {
        audio,
        length: Flicks::from_millis(31 * 60_000),
        language: None,
    };
    let result = providers.transcriber.run(&request).await;
    assert!(matches!(result, Err(ProviderError::Unsupported(m)) if m.contains("30 minutes")));
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn the_key_never_appears_in_debug_output() {
    let server = MockServer::start().await;
    let (gemini, providers) = client_for(&server);
    assert!(!format!("{gemini:?}").contains(KEY));
    assert!(!format!("{:?}", providers.name).contains(KEY));
    assert!(!format!("{:?}", providers.models).contains(KEY));
}

#[tokio::test]
async fn the_provider_carries_the_models_from_the_file() {
    let server = MockServer::start().await;
    let (_, providers) = client_for(&server);
    assert_eq!(providers.name, "gemini");
    assert_eq!(providers.models.image, "gemini-nano-banana-2.1");
    assert_eq!(providers.models.speech, "gemini-3.8-flash-lite-tts");
    assert_eq!(providers.models.transcribe, "gemini-3.5-transcribe");
    assert_eq!(providers.models.music, "lyria-3.5");
    assert_eq!(providers.models.text, "gemini-3.8-flash");
    assert_eq!(
        providers.image.estimate(&image_request()).cost,
        Micros(50_400)
    );
}

#[tokio::test]
async fn grounded_research_sends_the_documented_request_and_keeps_sources() {
    let server = MockServer::start().await;
    let request_fixture = fixture("research_request.json");
    interactions()
        .and(header("api-revision", "2026-05-20"))
        .and(body_json(request_fixture.clone()))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("research_response.json")))
        .expect(1)
        .mount(&server)
        .await;
    let (_, providers) = client_for(&server);
    let request = ResearchRequest {
        topic: "solid-state batteries".into(),
        thesis: "stack pressure matters".into(),
        prompt: request_fixture["input"].as_str().unwrap().to_string(),
        prompt_version: "research.v1".into(),
    };
    let (research, record) = providers.researcher.run(&request).await.unwrap();
    let claims: Vec<(&str, Vec<&str>)> = research
        .claims
        .iter()
        .map(|c| {
            (
                c.text.as_str(),
                c.sources.iter().map(|s| s.url.as_str()).collect(),
            )
        })
        .collect();
    assert_eq!(
        claims,
        [
            (
                "Sulfide electrolytes conduct lithium ions at room temperature.",
                vec!["https://example.org/sulfide"]
            ),
            (
                "Stack pressure keeps the layers in contact.",
                vec!["https://example.org/pressure"]
            ),
            ("Costs are expected to fall.", vec![]),
        ]
    );
    assert_eq!(research.claims[0].sources[0].title, "example.org");
    assert!(research.summary.starts_with("Sulfide electrolytes"));
    // One search ($0.014) plus a little text.
    assert!(
        record.cost >= Micros(14_000) && record.cost < Micros(15_000),
        "{}",
        record.cost
    );
    assert_eq!(record.model, "gemini-3.8-flash");
}

#[tokio::test]
async fn research_with_no_text_or_no_sentences_is_a_bad_response() {
    for body in [
        json!({ "status": "completed", "steps": [{ "type": "google_search_call", "arguments": { "queries": ["x"] } }] }),
        json!({ "status": "completed", "steps": [{ "type": "model_output", "content": [{ "type": "text", "text": "   " }] }] }),
    ] {
        let server = MockServer::start().await;
        interactions()
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .mount(&server)
            .await;
        let (_, providers) = client_for(&server);
        let request = ResearchRequest {
            topic: "t".into(),
            thesis: "t".into(),
            prompt: "p".into(),
            prompt_version: "v".into(),
        };
        let result = providers.researcher.run(&request).await;
        assert!(
            matches!(result, Err(ProviderError::BadResponse(_))),
            "{result:?}"
        );
    }
}

#[tokio::test]
async fn structured_text_sends_the_schema_and_checks_the_answer() {
    let request_fixture = fixture("text_request.json");
    let request = TextRequest {
        prompt: request_fixture["input"].as_str().unwrap().to_string(),
        schema: request_fixture["response_format"]["schema"].clone(),
        prompt_version: "storyboard.v1".into(),
    };
    let server = MockServer::start().await;
    interactions()
        .and(header("api-revision", "2026-05-20"))
        .and(body_json(request_fixture.clone()))
        .respond_with(ResponseTemplate::new(200).set_body_json(fixture("text_response.json")))
        .expect(1)
        .mount(&server)
        .await;
    let (_, providers) = client_for(&server);
    let (value, record) = providers.text.run(&request).await.unwrap();
    assert_eq!(value["title"], "Solid state");
    assert_eq!(value["scenes"].as_array().unwrap().len(), 2);
    // 18 tokens in, 64 + 40 thinking tokens out, at $1.50 and $7.50 a million.
    assert_eq!(record.cost, Micros(27 + 780));

    // Not JSON, or JSON that does not fit the schema, is refused.
    for text in [
        "Here is your plan: scenes...",
        "{\"title\": \"only a title\"}",
        "{\"title\": 7, \"scenes\": []}",
    ] {
        let body = json!({ "status": "completed", "steps": [{ "type": "model_output", "content": [{ "type": "text", "text": text }] }] });
        let server = MockServer::start().await;
        interactions()
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .mount(&server)
            .await;
        let (_, providers) = client_for(&server);
        let result = providers.text.run(&request).await;
        assert!(
            matches!(result, Err(ProviderError::BadResponse(_))),
            "{text}: {result:?}"
        );
    }
}

#[tokio::test]
async fn the_models_a_key_can_list_are_reported_with_the_text_alternatives_checked() {
    let server = MockServer::start().await;
    let mut listed = fixture("models.json");
    listed["models"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "name": "models/gemini-4-argon" }));
    Mock::given(method("GET"))
        .and(path("/v1beta/models"))
        .respond_with(ResponseTemplate::new(200).set_body_json(listed))
        .expect(1)
        .mount(&server)
        .await;
    let (gemini, _) = client_for(&server);
    let report = gemini.model_report().await.unwrap();
    assert_eq!(
        report.listed,
        [
            "gemini-3.5-transcribe",
            "gemini-3.8-flash",
            "gemini-3.8-flash-lite-tts",
            "gemini-4-argon",
            "gemini-nano-banana-2.1"
        ]
    );
    assert_eq!(report.missing, ["lyria-3.5"]);
    assert_eq!(
        report.alternatives_missing,
        [
            "gemini-4-hydrogen",
            "gemini-4-carbon",
            "gemini-3.1-pro-preview",
            "gemini-3.5-flash-lite",
            "gemini-3.1-flash-lite"
        ],
        "argon is listed; the other alternatives are not"
    );
}

#[tokio::test]
async fn a_model_that_thinks_more_is_estimated_higher_and_never_below_what_it_cost() {
    // The live test of 2026-11-13: research with gemini-4-hydrogen cost $0.1507 and its estimate was
    // $0.0572; the script after it cost $0.0203 against $0.0324. Both must now be covered.
    let server = MockServer::start().await;
    let usual = topslate_data::load().unwrap().gemini;
    let providers_for = |file: topslate_data::ProviderFile| {
        Gemini::new(
            file,
            Secret::new(KEY.to_string()),
            Some(server.uri().parse().unwrap()),
        )
        .unwrap()
        .providers()
    };
    let research = ResearchRequest {
        topic: "t".repeat(100),
        thesis: "h".repeat(200),
        prompt: "p".repeat(600),
        prompt_version: "research.v1".into(),
    };
    let script = TextRequest {
        prompt: "p".repeat(2_000),
        schema: json!({"type": "object"}),
        prompt_version: "storyboard.v1".into(),
    };

    let hydrogen = providers_for(usual.with_text_model("gemini-4-hydrogen").unwrap());
    assert!(hydrogen.researcher.estimate(&research).cost >= Micros(150_702));
    assert!(hydrogen.text.estimate(&script).cost >= Micros(20_305));

    // A model with no figure of its own is estimated as before: 2,000 tokens out for research (plus
    // three searches), 4,000 for the script.
    let usual_providers = providers_for(usual.clone());
    assert_eq!(
        usual_providers.researcher.estimate(&research).cost,
        topslate_providers::pricing::research(&usual, 600, 2_000)
    );
    assert_eq!(
        usual_providers.text.estimate(&script).cost,
        topslate_providers::pricing::text(&usual, 2_000, 4_000)
    );
}

fn report(listed: &[&str], missing: &[&str]) -> topslate_providers::gemini::ModelReport {
    topslate_providers::gemini::ModelReport {
        listed: listed.iter().map(|s| s.to_string()).collect(),
        missing: missing.iter().map(|s| s.to_string()).collect(),
        alternatives_missing: Vec::new(),
    }
}

#[test]
fn a_withdrawn_model_is_reported_with_the_models_the_list_offers_instead() {
    let file = topslate_data::load().unwrap().gemini;
    let listed = [
        "gemini-nano-banana-2.1",
        "gemini-3.1-flash-image",
        "gemini-3.5-transcribe",
        "lyria-3.5",
        "gemini-3.8-flash",
        "gemini-3.8-flash-tts",
        "gemini-3.1-flash-tts-preview",
        "gemini-4-argon",
        "gemini-4-hydrogen",
    ];

    // The voice model is gone: the other speech models in the list are offered, sorted, and no
    // model of another kind is.
    let voices = report(&listed, &["gemini-3.8-flash-lite-tts"]).problems(&file);
    assert_eq!(voices.len(), 1);
    assert_eq!(voices[0].kind, "voices");
    assert_eq!(voices[0].name, "gemini-3.8-flash-lite-tts");
    assert_eq!(
        voices[0].alternatives,
        ["gemini-3.1-flash-tts-preview", "gemini-3.8-flash-tts"]
    );

    // The text model is gone: the alternatives the data file knows that the list has, in the
    // data file's order (hydrogen is listed before argon there; the others are not in the list).
    let text = report(&listed, &["gemini-3.8-flash"]).problems(&file);
    assert_eq!(text[0].kind, "text");
    assert_eq!(
        text[0].alternatives,
        ["gemini-4-hydrogen", "gemini-4-argon"]
    );

    // Two gone at once are both reported; a model with nothing to replace it says so with none.
    let two = report(
        &["gemini-3.8-flash"],
        &["gemini-nano-banana-2.1", "lyria-3.5"],
    )
    .problems(&file);
    assert_eq!(
        two.iter().map(|p| p.kind).collect::<Vec<_>>(),
        ["pictures", "music"]
    );
    assert!(two.iter().all(|p| p.alternatives.is_empty()));

    assert!(report(&listed, &[]).problems(&file).is_empty());
}
