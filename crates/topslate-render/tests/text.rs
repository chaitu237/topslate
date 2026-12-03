//! Captions and callouts.

mod common;

use std::collections::BTreeMap;

use common::*;
use topslate_core::{Flicks, SceneId, WordCue};
use topslate_render::{caption_lines, contrast_ratio, uncovered_characters};

const HIGHLIGHT: [u8; 3] = [0xFB, 0xBF, 0x24];

fn only_scene_one(words: Vec<WordCue>) -> BTreeMap<SceneId, Vec<WordCue>> {
    BTreeMap::from([(SceneId::new("scene_01"), words)])
}

#[test]
fn phrases_break_at_the_limit_and_keep_long_words_whole() {
    let words = cues(
        &[
            "one",
            "two",
            "three",
            "four",
            "Pneumonoultramicroscopicsilicov",
            "five",
            "six",
            "seven",
            "eight",
        ],
        300,
    );
    let lines = caption_lines(&words, 20);
    let texts: Vec<String> = lines
        .iter()
        .map(|l| {
            l.words
                .iter()
                .map(|w| w.word.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    assert_eq!(
        texts,
        [
            "one two three four",
            "Pneumonoultramicroscopicsilicov",
            "five six seven eight"
        ]
    );
    assert_eq!(lines[0].start, Flicks::ZERO);
    for pair in lines.windows(2) {
        assert_eq!(pair[0].end, pair[1].start, "contiguous");
    }
    assert_eq!(lines.last().unwrap().end, Flicks::from_millis(9 * 300));
    assert!(caption_lines(&[], 20).is_empty());
}

#[test]
fn a_sentence_end_or_a_pause_starts_a_new_phrase() {
    let mut words = cues(&["It", "works.", "Then", "a", "pause", "here"], 300);
    // A second's silence before "here".
    words[5].start = Flicks::from_millis(2_500);
    words[5].end = Flicks::from_millis(2_800);
    let lines = caption_lines(&words, 32);
    let counts: Vec<usize> = lines.iter().map(|l| l.words.len()).collect();
    assert_eq!(counts, [2, 3, 1]);
}

#[test]
fn the_spoken_word_is_highlighted() {
    let (project, pictures) = project_with(flat(640, 360, [20, 30, 60]));
    let words = only_scene_one(cues(
        &["Solid", "state", "batteries", "change", "everything"],
        400,
    ));
    let target = landscape(640, 360);
    let in_third = render_with(
        &project,
        &pictures,
        &words,
        Flicks::from_millis(900),
        &target,
    );
    let in_first = render_with(
        &project,
        &pictures,
        &words,
        Flicks::from_millis(100),
        &target,
    );
    assert_matches_reference("caption_word3", &in_third);
    let (third, first) = (
        count(&in_third, HIGHLIGHT, 30),
        count(&in_first, HIGHLIGHT, 30),
    );
    assert!(third > 50 && first > 50, "{third} {first}");
    assert!(
        third > first,
        "the third word is longer: {third} vs {first}"
    );
    // The highlight sits further right when the third word is spoken.
    let (x3, _) = centre_of(&in_third, HIGHLIGHT, 30);
    let (x1, _) = centre_of(&in_first, HIGHLIGHT, 30);
    assert!(x3 > x1 + 40.0, "{x1} then {x3}");
    // Between the phrase's words nothing is highlighted but the text stays.
    let after = render_with(
        &project,
        &pictures,
        &words,
        Flicks::from_millis(2_100),
        &target,
    );
    assert_eq!(count(&after, HIGHLIGHT, 30), 0);
}

#[test]
fn captions_stay_inside_the_safe_zone_in_both_shapes() {
    let long: Vec<&str> =
        "Ceramic sulfide separators only work when paired with isostatic stack pressure across every cell"
            .split(' ')
            .collect();
    let words = only_scene_one(cues(&long, 200));
    for (target, zone) in [
        (landscape(1920, 1080), (0.05, 0.05, 0.08)),
        (vertical(1080, 1920), (0.06, 0.12, 0.22)),
    ] {
        let (project, pictures) = project_with(flat(1600, 900, [240, 240, 240]));
        let bare = render(&project, &pictures, Flicks::from_millis(50), &target);
        for at in [50, 1_300, 2_600] {
            let with = render_with(
                &project,
                &pictures,
                &words,
                Flicks::from_millis(at),
                &target,
            );
            let (left, top, right, bottom) =
                changed_area(&bare, &with).expect("the caption is drawn");
            let (w, h) = (target.size.width as f32, target.size.height as f32);
            let (side, top_zone, bottom_zone) = zone;
            assert!(left as f32 >= w * side - 1.0, "{target:?} left {left}");
            assert!(
                right as f32 <= w * (1.0 - side) + 1.0,
                "{target:?} right {right}"
            );
            assert!(
                bottom as f32 <= h * (1.0 - bottom_zone) + 1.0,
                "{target:?} bottom {bottom}"
            );
            assert!(top as f32 >= h * top_zone, "{target:?} top {top}");
            assert!(
                (bottom - top) as f32 <= h * 0.25,
                "{target:?}: at most two lines"
            );
        }
    }
}

#[test]
fn a_dark_band_appears_on_a_bright_picture_and_not_on_a_dark_one() {
    let words = only_scene_one(cues(&["Readable", "on", "anything"], 500));
    let target = landscape(640, 360);

    let (project, pictures) = project_with(flat(640, 360, [250, 250, 250]));
    let frame = render_with(
        &project,
        &pictures,
        &words,
        Flicks::from_millis(100),
        &target,
    );
    // Darker than the picture right beside the text, but not black.
    let darkened = pixels(&frame)
        .filter(|p| p[0] < 200 && p[0] > 40 && p[0] == p[2])
        .count();
    assert!(darkened > 2_000, "{darkened}");

    // On a dark picture the text is already readable: no pixel gets darker.
    // (Red and green only: the yellow highlight has less blue than the picture.)
    let picture = [40, 40, 90];
    let (project, pictures) = project_with(flat(640, 360, picture));
    let frame = render_with(
        &project,
        &pictures,
        &words,
        Flicks::from_millis(100),
        &target,
    );
    assert!(
        count(&frame, [255, 255, 255], 10) > 100,
        "the text is drawn"
    );
    assert!(pixels(&frame).all(|p| p[0] >= picture[0] && p[1] >= picture[1]));
}

#[test]
fn contrast_formula_matches_known_values() {
    assert!((contrast_ratio([255, 255, 255], [0, 0, 0]) - 21.0).abs() < 0.01);
    assert!((contrast_ratio([0, 0, 0], [255, 255, 255]) - 21.0).abs() < 0.01);
    let grey = contrast_ratio([0x77, 0x77, 0x77], [255, 255, 255]);
    assert!((4.4..4.5).contains(&grey), "{grey}");
    assert!((contrast_ratio([10, 20, 30], [10, 20, 30]) - 1.0).abs() < 1e-6);
}

#[test]
fn devanagari_is_shaped_and_drawn() {
    let text = "बॅटरी तंत्रज्ञान बदलत आहे";
    let compositor = compositor();
    assert_eq!(
        uncovered_characters(text, compositor.fonts()),
        Vec::<char>::new()
    );
    let words: Vec<&str> = text.split(' ').collect();
    let (project, pictures) = project_with(flat(640, 360, [20, 30, 60]));
    let frame = render_with(
        &project,
        &pictures,
        &only_scene_one(cues(&words, 500)),
        Flicks::from_millis(100),
        &landscape(640, 360),
    );
    assert_matches_reference("caption_marathi", &frame);
    assert!(count(&frame, [255, 255, 255], 10) > 300);
}

#[test]
fn bengali_is_shaped_and_drawn() {
    assert_indic_script_renders("caption_bengali", "ব্যাটারি প্রযুক্তি বদলাচ্ছে");
}

#[test]
fn tamil_is_shaped_and_drawn() {
    assert_indic_script_renders("caption_tamil", "சக்தி முக்கிய மின்கலம்");
}

#[test]
fn telugu_is_shaped_and_drawn() {
    assert_indic_script_renders("caption_telugu", "శక్తివంతమైన బ్యాటరీ సాంకేతికత");
}

#[test]
fn gujarati_is_shaped_and_drawn() {
    assert_indic_script_renders("caption_gujarati", "શક્તિશાળી બેટરી તકનીક");
}

#[test]
fn kannada_is_shaped_and_drawn() {
    assert_indic_script_renders("caption_kannada", "ಶಕ್ತಿಶಾಲಿ ಬ್ಯಾಟರಿ ತಂತ್ರಜ್ಞಾನ");
}

#[test]
fn malayalam_is_shaped_and_drawn() {
    assert_indic_script_renders("caption_malayalam", "ശക്തിയുള്ള ബാറ്ററി സാങ്കേതികം");
}

#[test]
fn gurmukhi_is_shaped_and_drawn() {
    assert_indic_script_renders("caption_gurmukhi", "ਪ੍ਰਭਾਵਸ਼ਾਲੀ ਬੈਟਰੀ ਤਕਨਾਲੋਜੀ");
}

#[test]
fn odia_is_shaped_and_drawn() {
    assert_indic_script_renders("caption_odia", "ଶକ୍ତିଶାଳୀ ବ୍ୟାଟେରୀ ପ୍ରଯୁକ୍ତି");
}

fn assert_indic_script_renders(reference_name: &str, text: &str) {
    let compositor = compositor();
    assert_eq!(
        uncovered_characters(text, compositor.fonts()),
        Vec::<char>::new(),
        "{reference_name}: uncovered characters"
    );
    let words: Vec<&str> = text.split(' ').collect();
    let (project, pictures) = project_with(flat(640, 360, [20, 30, 60]));
    let frame = render_with(
        &project,
        &pictures,
        &only_scene_one(cues(&words, 500)),
        Flicks::from_millis(100),
        &landscape(640, 360),
    );
    assert!(
        count(&frame, [255, 255, 255], 10) > 250,
        "{reference_name}: expected caption ink"
    );
    assert_matches_reference(reference_name, &frame);
}

#[test]
fn emoji_and_unknown_characters_are_reported_and_left_out() {
    let compositor = compositor();
    assert_eq!(
        uncovered_characters("fast 🔋 charge", compositor.fonts()),
        vec!['🔋']
    );
    assert_eq!(
        uncovered_characters("plain words, 42%", compositor.fonts()),
        vec![]
    );
    assert_eq!(
        uncovered_characters("日本 日", compositor.fonts()),
        vec!['日', '本']
    );

    let (project, pictures) = project_with(flat(640, 360, [20, 30, 60]));
    let target = landscape(640, 360);
    let mut with_emoji = cues(&["fast", "🔋", "charge"], 400);
    let mut without = with_emoji.clone();
    without.remove(1);
    let a = render_with(
        &project,
        &pictures,
        &only_scene_one(with_emoji.clone()),
        Flicks::from_millis(100),
        &target,
    );
    let b = render_with(
        &project,
        &pictures,
        &only_scene_one(without.clone()),
        Flicks::from_millis(100),
        &target,
    );
    assert_eq!(a.rgba, b.rgba);
    // A word that is nothing but an uncovered character never panics.
    with_emoji.truncate(2);
    with_emoji.remove(0);
    render_with(
        &project,
        &pictures,
        &only_scene_one(with_emoji),
        Flicks::from_millis(500),
        &target,
    );
    without.clear();
    render_with(
        &project,
        &pictures,
        &only_scene_one(without),
        Flicks::from_millis(500),
        &target,
    );
}

#[test]
fn empty_cues_and_no_callout_draw_nothing() {
    let (project, pictures) = project_with(flat(640, 360, [20, 30, 60]));
    let target = landscape(640, 360);
    let bare = render(&project, &pictures, Flicks::from_millis(100), &target);
    let empty = render_with(
        &project,
        &pictures,
        &only_scene_one(vec![]),
        Flicks::from_millis(100),
        &target,
    );
    let blank_word = render_with(
        &project,
        &pictures,
        &only_scene_one(cues(&["", "  "], 300)),
        Flicks::from_millis(100),
        &target,
    );
    assert_eq!(bare.rgba, empty.rgba);
    assert_eq!(bare.rgba, blank_word.rgba);
}

#[test]
fn the_callout_fades_in_inside_the_top_safe_zone() {
    let (mut project, pictures) = project_with(flat(640, 360, [20, 30, 60]));
    let target = landscape(640, 360);
    let bare = render(&project, &pictures, Flicks::from_millis(700), &target);
    project.sequence.scenes[0].callout = Some("Gravimetric Density: 450 Wh/kg".into());
    let difference = |ms: i64| -> u64 {
        let frame = render(&project, &pictures, Flicks::from_millis(ms), &target);
        pixels(&frame)
            .zip(pixels(&bare))
            .map(|(a, b)| {
                a.iter()
                    .zip(b)
                    .map(|(x, y)| u64::from(x.abs_diff(y)))
                    .sum::<u64>()
            })
            .sum()
    };
    let (d0, d1, d2, d3) = (
        difference(0),
        difference(250),
        difference(600),
        difference(3_000),
    );
    assert_eq!(d0, 0);
    assert!(d1 > 0 && d1 < d2, "{d1} {d2}");
    assert_eq!(d2, d3, "fully shown after half a second");

    let shown = render(&project, &pictures, Flicks::from_millis(3_000), &target);
    let (left, top, right, bottom) = changed_area(&bare, &shown).unwrap();
    assert!(
        top as f32 >= 360.0 * 0.05 && left as f32 >= 640.0 * 0.05,
        "({left}, {top})"
    );
    assert!(
        right as f32 <= 640.0 * 0.95 && bottom < 180,
        "({right}, {bottom})"
    );
}

#[test]
fn guides_are_drawn_only_when_asked() {
    let (project, pictures) = project_with(flat(640, 360, [20, 30, 60]));
    let mut target = landscape(640, 360);
    let plain = render(&project, &pictures, Flicks::ZERO, &target);
    target.guides = true;
    let guided = render(&project, &pictures, Flicks::ZERO, &target);
    assert_ne!(plain.rgba, guided.rgba);
}
