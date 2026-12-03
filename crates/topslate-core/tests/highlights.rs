//! Recorded answers for D7. The word list is one word a second, and every tenth
//! word ends a sentence, so each expected moment can be worked out by hand.

use topslate_core::Flicks;
use topslate_core::highlights::{check_answer, evenly_spaced};

fn ms(value: i64) -> Flicks {
    Flicks::from_millis(value)
}

/// 200 words. Word `n` (from 1) runs from `n - 1` seconds to `n` seconds.
/// Words 10, 20, 30, … end a sentence.
fn talk() -> Vec<topslate_core::highlights::Spoken> {
    (1..=200)
        .map(|n| topslate_core::highlights::Spoken {
            text: if n % 10 == 0 {
                "word.".to_string()
            } else {
                "word".to_string()
            },
            start: ms((n - 1) * 1_000),
            end: ms(n * 1_000),
        })
        .collect()
}

#[test]
fn a_recorded_answer_that_fits_is_five_moments() {
    let moments = check_answer(
        include_str!("fixtures/highlights-good.json"),
        &talk(),
        5,
        ms(30_000),
        ms(60_000),
    )
    .unwrap();
    assert_eq!(moments.len(), 5);
    assert!(moments.iter().all(|m| m.note.is_none()), "{moments:?}");
    assert_eq!(
        moments
            .iter()
            .map(|m| (m.first, m.last))
            .collect::<Vec<_>>(),
        [(1, 40), (41, 80), (81, 120), (121, 160), (161, 200)]
    );
}

#[test]
fn a_moment_off_a_sentence_is_moved_and_the_move_is_said() {
    let json = r#"{"highlights":[
        {"first": 2, "last": 39, "title": "Nearly", "reason": "Close to a sentence.", "hook": "Nearly."}
    ]}"#;
    let moments = check_answer(json, &talk(), 1, ms(30_000), ms(60_000)).unwrap();
    assert_eq!((moments[0].first, moments[0].last), (1, 40));
    let note = moments[0].note.as_deref().unwrap();
    assert!(note.contains("word 2") && note.contains("word 1"), "{note}");
    assert!(
        note.contains("word 39") && note.contains("word 40"),
        "{note}"
    );
}

#[test]
fn overlapping_out_of_range_too_short_and_extra_fields_are_refused() {
    let words = talk();
    let range = (ms(30_000), ms(60_000));
    let overlap = check_answer(
        include_str!("fixtures/highlights-overlap.json"),
        &words,
        2,
        range.0,
        range.1,
    )
    .unwrap_err();
    assert!(overlap.contains("word 31"), "{overlap}");
    let outside = check_answer(
        include_str!("fixtures/highlights-out-of-range.json"),
        &words,
        1,
        range.0,
        range.1,
    )
    .unwrap_err();
    assert!(
        outside.contains("201") && outside.contains("1 to 200"),
        "{outside}"
    );
    let short = check_answer(
        include_str!("fixtures/highlights-too-short.json"),
        &words,
        1,
        range.0,
        range.1,
    )
    .unwrap_err();
    assert!(short.contains("10.0") && short.contains("30.0"), "{short}");
    let extra = check_answer(
        include_str!("fixtures/highlights-extra.json"),
        &words,
        1,
        range.0,
        range.1,
    )
    .unwrap_err();
    assert!(
        extra.contains("score") && extra.contains("not asked for"),
        "{extra}"
    );
}

#[test]
fn the_stand_in_spaces_five_moments_evenly_and_a_short_talk_is_refused() {
    let moments = evenly_spaced(&talk(), 5, ms(30_000), ms(60_000)).unwrap();
    assert_eq!(
        moments
            .iter()
            .map(|m| (m.first, m.last))
            .collect::<Vec<_>>(),
        [(1, 40), (41, 80), (81, 120), (121, 160), (161, 200)]
    );
    let err = evenly_spaced(&talk(), 5, ms(50_000), ms(60_000)).unwrap_err();
    assert!(err.contains("not enough"), "{err}");
}

/// 600 words a second apart, with a sentence mark only on every 70th: the way the local recogniser
/// writes a long Marathi talk, with a sentence a minute or more long.
fn sparse_talk() -> Vec<topslate_core::highlights::Spoken> {
    (1..=600)
        .map(|n| topslate_core::highlights::Spoken {
            text: if n % 70 == 0 {
                "शब्द।".to_string()
            } else {
                "शब्द".to_string()
            },
            start: ms((n - 1) * 1_000),
            end: ms(n * 1_000),
        })
        .collect()
}

#[test]
fn when_no_sentence_fits_the_length_the_moment_keeps_its_words_and_says_so() {
    // Every sentence is 70 s, over the 60 s limit, so no sentence start and end can be used.
    let moments = evenly_spaced(&sparse_talk(), 5, ms(30_000), ms(60_000)).unwrap();
    assert_eq!(moments.len(), 5);
    for moment in &moments {
        let seconds = moment.last - moment.first + 1;
        assert!((30..=60).contains(&seconds), "{moment:?}");
        let note = moment.note.as_deref().unwrap_or("");
        assert!(note.contains("no sentence"), "{note}");
    }
}

#[test]
fn a_sentence_that_fits_is_still_preferred_to_the_words_as_asked() {
    // A sentence every 40 s: each moment can start and end on one, so it does, with no fallback.
    let words: Vec<_> = sparse_talk()
        .into_iter()
        .enumerate()
        .map(|(i, mut w)| {
            w.text = if (i + 1) % 40 == 0 {
                "शब्द।".into()
            } else {
                "शब्द".into()
            };
            w
        })
        .collect();
    let moments = evenly_spaced(&words, 5, ms(30_000), ms(60_000)).unwrap();
    for moment in &moments {
        assert_eq!(moment.last % 40, 0, "{moment:?}");
        assert!(!moment.note.as_deref().unwrap_or("").contains("no sentence"));
    }
}

#[test]
fn a_long_word_at_the_end_of_a_window_does_not_push_a_moment_past_the_length() {
    // Word 60 runs from 58.5 s to 61 s: its middle is inside the first 60 s window, its end is not.
    let mut words = sparse_talk();
    words[59].start = ms(58_500);
    words[59].end = ms(61_000);
    let moments = evenly_spaced(&words, 5, ms(30_000), ms(60_000)).unwrap();
    for moment in &moments {
        let length = words[moment.last - 1].end.0 - words[moment.first - 1].start.0;
        assert!(length <= ms(60_000).0, "{moment:?}: {length}");
    }
}
