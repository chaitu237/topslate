//! The registry (F2): every model the program can use, listed by what it can do, with its price
//! rule. Every model used today is in it, and its estimate equals today's, to the micro-dollar.

use topslate_core::{Flicks, Micros};
use topslate_data::catalog::{Capability, Usage};
use topslate_providers::registry::Registry;
use topslate_providers::{ImageSize, pricing};

fn data() -> topslate_data::Data {
    topslate_data::load().unwrap()
}

fn sized(size: &str) -> Usage {
    let mut usage = Usage::default();
    usage.choices.insert("size".into(), size.into());
    usage
}

fn long(ms: i64) -> Usage {
    Usage {
        seconds_ms: Some(ms),
        ..Usage::default()
    }
}

fn tokens(chars: usize, out: u32) -> Usage {
    Usage {
        tokens_in: Some(chars.div_ceil(4) as u64),
        tokens_out: Some(u64::from(out)),
        ..Usage::default()
    }
}

#[test]
fn gemini_pictures_voices_timings_and_music_cost_what_they_cost_today() {
    let data = data();
    let g = &data.gemini;
    let r = Registry::built_in(&data);
    let image = r
        .get("gemini", &g.image.model)
        .expect("the picture model is listed");
    assert!(image.can(Capability::Image));
    for (word, size) in [
        ("1k", ImageSize::K1),
        ("2k", ImageSize::K2),
        ("4k", ImageSize::K4),
    ] {
        assert_eq!(
            image.estimate(&sized(word)).unwrap(),
            pricing::image(g, size),
            "{word}"
        );
    }
    let speech = r
        .get("gemini", &g.speech.model)
        .expect("the voice model is listed");
    for words in [1, 7, 26, 100, 389, 1000] {
        let ms = pricing::speech_length(g, words).to_millis();
        assert_eq!(
            speech.estimate(&long(ms)).unwrap(),
            pricing::speech(g, words),
            "{words} words"
        );
    }
    let ears = r
        .get("gemini", &g.transcribe.model)
        .expect("the transcriber is listed");
    for ms in [0, 1, 59_999, 60_000, 60_001, 3_600_000] {
        assert_eq!(
            ears.estimate(&long(ms)).unwrap(),
            pricing::transcribe(g, Flicks::from_millis(ms)),
            "{ms} ms"
        );
    }
    let music = r
        .get("gemini", &g.music.model)
        .expect("the music model is listed");
    assert_eq!(
        music.estimate(&Usage::default()).unwrap(),
        pricing::music(g)
    );
}

#[test]
fn every_text_model_and_research_costs_what_it_costs_today() {
    let data = data();
    let g = &data.gemini;
    let r = Registry::built_in(&data);
    let cases = [(1, 1), (2_500, 4_000), (12_345, 8_192), (100_000, 20_000)];
    for model in std::iter::once(&g.text).chain(g.text_alternatives.iter()) {
        let entry = r
            .get("gemini", &model.model)
            .expect("each Gemini text model is listed");
        assert!(entry.can(Capability::Text));
        for (chars, out) in cases {
            assert_eq!(
                entry.estimate(&tokens(chars, out)).unwrap(),
                pricing::text_of(model, chars, out),
                "{} {chars} {out}",
                model.model
            );
        }
    }
    let research = r
        .by_capability(Capability::Research)
        .into_iter()
        .find(|e| e.provider == "gemini")
        .expect("research with search is listed");
    for (chars, out) in cases {
        assert_eq!(
            research.estimate(&tokens(chars, out)).unwrap(),
            pricing::research(g, chars, out),
            "research {chars} {out}"
        );
    }
    for model in &data.anthropic.models {
        let entry = r
            .get("anthropic", &model.model)
            .expect("each Anthropic model is listed");
        for (chars, out) in cases {
            assert_eq!(
                entry.estimate(&tokens(chars, out)).unwrap(),
                pricing::text_of(model, chars, out)
            );
        }
    }
    for profile in &data.compatible.profiles {
        for model in &profile.models {
            let provider = format!("openai-compatible:{}", profile.name);
            let entry = r
                .get(&provider, &model.model)
                .unwrap_or_else(|| panic!("{provider} {} is listed", model.model));
            for (chars, out) in cases {
                assert_eq!(
                    entry.estimate(&tokens(chars, out)).unwrap(),
                    pricing::text_of(model, chars, out)
                );
            }
        }
    }
}

#[test]
fn the_placeholders_are_listed_for_what_they_make_and_cost_nothing() {
    let r = Registry::built_in(&data());
    for (capability, id) in [
        (Capability::Image, "stand-in-image"),
        (Capability::Speech, "stand-in-voice"),
        (Capability::Music, "stand-in-music"),
        (Capability::Transcribe, "stand-in-ears"),
        (Capability::Text, "stand-in-text"),
        (Capability::Research, "stand-in-research"),
    ] {
        let entry = r.get("stand-in", id).unwrap_or_else(|| panic!("{id}"));
        assert!(entry.can(capability));
        assert_eq!(entry.estimate(&long(10_000)).unwrap(), Micros::ZERO);
    }
}

#[test]
fn models_are_found_by_what_they_can_do_and_providers_are_listed_once() {
    let r = Registry::built_in(&data());
    let pictures = r.by_capability(Capability::Image);
    assert!(pictures.iter().any(|e| e.provider == "stand-in"));
    assert!(pictures.iter().any(|e| e.provider == "gemini"));
    // Only the placeholder makes video so far (E12b); a real video provider needs the owner's yes.
    let video = r.by_capability(Capability::Video);
    assert!(
        !video.is_empty() && video.iter().all(|e| e.provider == "stand-in"),
        "{video:?}"
    );
    let providers = r.providers();
    for p in ["stand-in", "gemini", "anthropic"] {
        assert_eq!(
            providers.iter().filter(|x| x.as_str() == p).count(),
            1,
            "{providers:?}"
        );
    }
}
