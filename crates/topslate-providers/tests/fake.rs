//! The capability interfaces, the price maths, and the stand-ins.

use std::fs;

use topslate_core::{Aspect, Flicks, Micros};
use topslate_media::{Ffmpeg, MediaKind};
use topslate_providers::fake::{self, Script};
use topslate_providers::{
    ImageRequest, ImageSize, MusicRequest, ProviderError, ResearchRequest, SpeechRequest,
    TextRequest, TranscribeRequest, pricing,
};

fn ffmpeg() -> Ffmpeg {
    Ffmpeg::locate().unwrap_or_else(|e| panic!("{e}. Build it with: bash tools/ffmpeg/build.sh"))
}

fn image(prompt: &str) -> ImageRequest {
    ImageRequest {
        prompt: prompt.into(),
        aspect: Aspect::Landscape,
        size: ImageSize::K2,
        prompt_version: "image.v1".into(),
    }
}

fn speech(text: &str) -> SpeechRequest {
    SpeechRequest {
        text: text.into(),
        voice: "Kore".into(),
        language: None,
        prompt_version: "speech.v1".into(),
    }
}

#[tokio::test]
async fn stand_ins_write_real_media_of_the_expected_length() {
    let ff = ffmpeg();
    let providers = fake::providers(&ff);
    let tmp = tempfile::tempdir().unwrap();

    let picture = tmp.path().join("p");
    let record = providers
        .image
        .run(&image("a dry room"), &picture)
        .await
        .unwrap();
    assert_eq!(record.cost, Micros::ZERO);
    let probe = ff.probe(&picture).unwrap();
    assert_eq!(probe.kind, MediaKind::Still);
    assert!(probe.width.unwrap() > probe.height.unwrap());

    // Different prompts give different pictures; the same prompt the same one.
    let other = tmp.path().join("q");
    let again = tmp.path().join("r");
    providers
        .image
        .run(&image("a battery"), &other)
        .await
        .unwrap();
    providers
        .image
        .run(&image("a dry room"), &again)
        .await
        .unwrap();
    assert_ne!(fs::read(&picture).unwrap(), fs::read(&other).unwrap());
    assert_eq!(fs::read(&picture).unwrap(), fs::read(&again).unwrap());

    let mut vertical = image("tall");
    vertical.aspect = Aspect::Vertical;
    let tall = tmp.path().join("t");
    providers.image.run(&vertical, &tall).await.unwrap();
    let probe = ff.probe(&tall).unwrap();
    assert!(probe.height.unwrap() > probe.width.unwrap());

    let voice = tmp.path().join("v");
    let words = "one two three four five six seven eight nine ten eleven twelve thirteen";
    providers.speech.run(&speech(words), &voice).await.unwrap();
    let probe = ff.probe(&voice).unwrap();
    assert_eq!(probe.kind, MediaKind::Audio);
    let ms = probe.duration.unwrap().to_millis();
    assert!((4_950..=5_050).contains(&ms), "{ms} ms for 13 words");

    let short = tmp.path().join("s");
    providers.speech.run(&speech("Hi"), &short).await.unwrap();
    assert!(ff.probe(&short).unwrap().duration.unwrap() >= Flicks::from_millis(500));

    let music = tmp.path().join("m");
    providers
        .music
        .run(
            &MusicRequest {
                prompt: "calm".into(),
                prompt_version: "music.v1".into(),
            },
            &music,
        )
        .await
        .unwrap();
    let ms = ff.probe(&music).unwrap().duration.unwrap().to_millis();
    assert!((29_900..=30_100).contains(&ms), "{ms}");
}

#[tokio::test]
async fn the_stand_in_transcriber_returns_one_cue_per_word_inside_the_audio() {
    let ff = ffmpeg();
    let providers = fake::providers(&ff);
    let tmp = tempfile::tempdir().unwrap();
    let voice = tmp.path().join("v");
    providers
        .speech
        .run(&speech("Solid state cells, at last."), &voice)
        .await
        .unwrap();
    let length = ff.probe(&voice).unwrap().duration.unwrap();
    let (cues, _) = providers
        .transcriber
        .run(&TranscribeRequest {
            audio: voice,
            length,
            language: None,
        })
        .await
        .unwrap();
    let words: Vec<&str> = cues.iter().map(|c| c.word.as_str()).collect();
    assert_eq!(words, ["Solid", "state", "cells,", "at", "last."]);
    assert!(cues.windows(2).all(|w| w[0].end <= w[1].start));
    assert!(cues.last().unwrap().end <= length);

    // Audio it did not make is not something it can hear.
    let foreign = tmp.path().join("f.wav");
    ff.test_tone(&foreign, Flicks::from_millis(500), 440)
        .unwrap();
    let result = providers
        .transcriber
        .run(&TranscribeRequest {
            audio: foreign,
            length: Flicks::from_millis(500),
            language: None,
        })
        .await;
    assert!(
        matches!(result, Err(ProviderError::Unsupported(_))),
        "{result:?}"
    );
}

#[tokio::test]
async fn research_and_text_stand_ins_answer_in_shape() {
    let ff = ffmpeg();
    let providers = fake::providers(&ff);
    let (research, _) = providers
        .researcher
        .run(&ResearchRequest {
            topic: "batteries".into(),
            thesis: "pressure matters".into(),
            prompt: "Research batteries.".into(),
            prompt_version: "research.v1".into(),
        })
        .await
        .unwrap();
    assert_eq!(research.claims.len(), 2);
    assert_eq!(
        research
            .claims
            .iter()
            .filter(|c| c.sources.is_empty())
            .count(),
        1
    );

    let schema = serde_json::json!({
        "type": "object",
        "required": ["title", "scenes"],
        "properties": {
            "title": { "type": "string" },
            "scenes": {
                "type": "array",
                "minItems": 2,
                "items": {
                    "type": "object",
                    "required": ["seconds", "camera"],
                    "properties": {
                        "seconds": { "type": "integer", "minimum": 3 },
                        "camera": { "type": "string", "enum": ["push_in_35mm", "ots_50mm"] },
                        "note": { "type": "string" }
                    }
                }
            }
        }
    });
    let (value, _) = providers
        .text
        .run(&TextRequest {
            prompt: "plan".into(),
            schema,
            prompt_version: "storyboard.v1".into(),
        })
        .await
        .unwrap();
    let scenes = value["scenes"].as_array().unwrap();
    assert_eq!(scenes.len(), 2);
    assert_eq!(scenes[0]["seconds"], 3);
    assert_eq!(scenes[0]["camera"], "push_in_35mm");
    assert!(scenes[0].get("note").is_none());
    assert!(value["title"].is_string());
}

#[tokio::test]
async fn a_scripted_stand_in_fails_as_told_then_succeeds() {
    let ff = ffmpeg();
    let tmp = tempfile::tempdir().unwrap();
    let script = Script::default()
        .image_fails(ProviderError::RateLimited { retry_after: None })
        .image_fails(ProviderError::Network("reset".into()))
        .image_garbage_when("broken scene")
        .text_returns(serde_json::json!({ "scenes": "lots" }));
    let providers = fake::scripted(&ff, None, script);
    let out = tmp.path().join("p");
    assert!(matches!(
        providers.image.run(&image("x"), &out).await,
        Err(ProviderError::RateLimited { .. })
    ));
    assert!(matches!(
        providers.image.run(&image("x"), &out).await,
        Err(ProviderError::Network(_))
    ));
    providers.image.run(&image("x"), &out).await.unwrap();
    assert_eq!(ff.probe(&out).unwrap().kind, MediaKind::Still);

    // A provider that answers with a web page under a picture's name.
    let page = tmp.path().join("page");
    providers
        .image
        .run(&image("the broken scene"), &page)
        .await
        .unwrap();
    assert!(ff.probe(&page).is_err());

    let (value, _) = providers
        .text
        .run(&TextRequest {
            prompt: "p".into(),
            schema: serde_json::json!({}),
            prompt_version: "v".into(),
        })
        .await
        .unwrap();
    assert_eq!(value["scenes"], "lots");
}

#[test]
fn only_transient_errors_are_retryable() {
    let cases = [
        (ProviderError::Network("x".into()), true),
        (ProviderError::RateLimited { retry_after: None }, true),
        (ProviderError::ServerBusy("x".into()), true),
        (ProviderError::Rejected("x".into()), false),
        (ProviderError::BadRequest("x".into()), false),
        (ProviderError::Auth, false),
        (ProviderError::BadResponse("x".into()), false),
        (ProviderError::HostNotAllowed("x".into()), false),
        (ProviderError::Unsupported("x".into()), false),
    ];
    for (error, retryable) in cases {
        assert_eq!(error.retryable(), retryable, "{error:?}");
    }
}

#[test]
fn estimates_follow_the_provider_file() {
    let file = topslate_data::load().unwrap().gemini;
    assert_eq!(pricing::image(&file, ImageSize::K1), Micros(33_600));
    assert_eq!(pricing::image(&file, ImageSize::K2), Micros(50_400));
    assert_eq!(pricing::image(&file, ImageSize::K4), Micros(113_000));
    // 26 words at 156 a minute is 10 seconds: one 10-second block.
    assert_eq!(
        pricing::speech_length(&file, 26),
        Flicks::from_millis(10_000)
    );
    assert_eq!(pricing::speech(&file, 26), Micros(3_000));
    assert_eq!(pricing::speech(&file, 27), Micros(6_000));
    assert_eq!(pricing::speech(&file, 0), Micros::ZERO);
    // Whole minutes, rounded up.
    assert_eq!(
        pricing::transcribe(&file, Flicks::from_millis(61_000)),
        Micros(10_000)
    );
    assert_eq!(
        pricing::transcribe(&file, Flicks::from_millis(60_000)),
        Micros(5_000)
    );
    assert_eq!(pricing::music(&file), Micros(80_000));
    // 4,000 characters is about 1,000 tokens in; 2,000 tokens out.
    assert_eq!(pricing::text(&file, 4_000, 2_000), Micros(1_500 + 15_000));
    assert_eq!(
        pricing::research(&file, 4_000, 2_000),
        Micros(1_500 + 15_000 + 3 * 14_000)
    );

    let priced = fake::priced(&ffmpeg(), &file);
    assert_eq!(priced.image.estimate(&image("x")).cost, Micros(50_400));
    assert_eq!(
        fake::providers(&ffmpeg()).image.estimate(&image("x")).cost,
        Micros::ZERO
    );
}

#[tokio::test]
async fn a_priced_stand_in_records_what_it_estimated() {
    let ff = ffmpeg();
    let file = topslate_data::load().unwrap().gemini;
    let providers = fake::priced(&ff, &file);
    let tmp = tempfile::tempdir().unwrap();
    let request = image("x");
    let record = providers
        .image
        .run(&request, &tmp.path().join("p"))
        .await
        .unwrap();
    assert_eq!(record.cost, providers.image.estimate(&request).cost);
    assert_eq!(record.model, "gemini-nano-banana-2.1");
    assert_eq!(record.prompt_version, "image.v1");
}
