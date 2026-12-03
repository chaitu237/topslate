//! D5: cutting footage by its words. The word list below is written by hand
//! in the shape the recogniser gives (a word, its start and its end in the
//! file), so each expected cut can be worked out on paper.

use topslate_core::testing::{fake_hash, seed_project};
use topslate_core::transcript::{CutError, CutRules, HeardWord, Select, heard_words, plan_cut};
use topslate_core::{AssetHash, Flicks, Footage, Project, WordCue, apply};

fn ms(value: i64) -> Flicks {
    Flicks::from_millis(value)
}

/// A talk heard from 10.2 s to 22.2 s of a two-minute file: a filler, a "तो"
/// inside a sentence, a long pause, a "मतलब" and a "तो" standing alone, and
/// silence at the end.
const WORDS: [(&str, i64, i64); 18] = [
    ("नमस्ते", 10_200, 10_700),
    ("दोस्तों", 10_750, 11_300),
    ("um", 11_900, 12_100),
    ("आज", 12_600, 12_900),
    ("हम", 12_950, 13_150),
    ("तो", 13_200, 13_350),
    ("फिर", 13_380, 13_700),
    ("बात", 13_750, 14_100),
    ("करेंगे।", 14_150, 14_800),
    ("मतलब,", 17_000, 17_400),
    ("बैटरी", 17_800, 18_300),
    ("के", 18_350, 18_450),
    ("बारे", 18_500, 18_800),
    ("में", 18_850, 19_000),
    ("तो", 20_000, 20_200),
    ("शुरू", 21_100, 21_500),
    ("करते", 21_550, 21_900),
    ("हैं।", 21_950, 22_200),
];

fn talk() -> AssetHash {
    fake_hash(7)
}

fn transcript(asset: &AssetHash) -> Option<Vec<WordCue>> {
    (asset == &talk()).then(|| {
        WORDS
            .iter()
            .map(|(word, start, end)| WordCue {
                word: (*word).to_string(),
                start: ms(*start),
                end: ms(*end),
            })
            .collect()
    })
}

/// The seed project with its second scene a 20-second clip of the talk from 10 s.
fn project() -> Project {
    let mut p = seed_project();
    let scene = &mut p.sequence.scenes[1];
    scene.picture = None;
    scene.voice = None;
    scene.narration = String::new();
    scene.duration = ms(20_000);
    scene.target_duration = ms(20_000);
    scene.footage = Some(Footage {
        file: "talk.mp4".to_string(),
        asset: talk(),
        source_in: ms(10_000),
        source_length: ms(120_000),
        reframe: Vec::new(),
    });
    p
}

fn rules() -> CutRules {
    CutRules {
        handle: ms(80),
        alone_gap: ms(250),
        always: vec!["um".into(), "uh".into()],
        alone: vec!["मतलब".into(), "अच्छा".into(), "तो".into()],
    }
}

fn words(p: &Project) -> Vec<HeardWord> {
    heard_words(p, &transcript)
}

/// The parts of the file that were cut out, in milliseconds.
fn removed(p: &Project, selects: &[Select]) -> Vec<(i64, i64)> {
    plan_cut(p, &words(p), selects, &rules())
        .unwrap()
        .removed
        .iter()
        .map(|r| (r.source_from.to_millis(), r.source_to.to_millis()))
        .collect()
}

#[test]
fn the_words_of_a_clip_are_numbered_and_placed_on_the_timeline() {
    let p = project();
    let heard = words(&p);
    assert_eq!(heard.len(), 18);
    let start = p.sequence.scene_start(1);
    assert_eq!(heard[0].number, 1);
    assert_eq!(heard[0].scene.as_str(), "scene_02");
    assert_eq!(heard[0].start, start + ms(200));
    assert_eq!(heard[0].end, start + ms(700));
    assert_eq!(heard[17].number, 18);
    assert_eq!(heard[17].source_end, ms(22_200));
    // A clip that starts later holds only the words inside it.
    let mut later = project();
    later.sequence.scenes[1].footage.as_mut().unwrap().source_in = ms(17_500);
    let heard = words(&later);
    assert_eq!(heard[0].word, "बैटरी");
    assert_eq!(heard[0].number, 1);
}

#[test]
fn fillers_and_long_pauses_give_the_expected_cut_list() {
    let p = project();
    // "um" always; "मतलब" and the second "तो" stand alone; the first "तो" is inside "हम तो फिर".
    assert_eq!(
        removed(&p, &[Select::Fillers]),
        [(11_380, 12_520), (14_880, 17_720), (19_080, 21_020)]
    );
    // Pauses over 0.8 s, each shortened to the two handles; the silence at the end goes too.
    // The pause after the lone "तो" is kept back: cutting it would leave a piece of 0.36 s.
    let plan = plan_cut(&p, &words(&p), &[Select::PausesOver(ms(800))], &rules()).unwrap();
    assert_eq!(
        plan.removed
            .iter()
            .map(|r| (r.source_from.to_millis(), r.source_to.to_millis()))
            .collect::<Vec<_>>(),
        [(14_880, 16_920), (19_080, 19_920), (22_280, 30_000)]
    );
    assert_eq!(plan.kept_back, 1);
    // Both at once: overlapping cuts become one.
    assert_eq!(
        removed(&p, &[Select::Fillers, Select::PausesOver(ms(800))]),
        [
            (11_380, 12_520),
            (14_880, 17_720),
            (19_080, 21_020),
            (22_280, 30_000)
        ]
    );
}

#[test]
fn a_filler_word_that_is_part_of_a_sentence_is_not_removed() {
    let p = project();
    let plan = plan_cut(&p, &words(&p), &[Select::Fillers], &rules()).unwrap();
    let after = apply(&p, &plan.command).unwrap().project;
    let left: Vec<String> = words(&after).into_iter().map(|w| w.word).collect();
    assert_eq!(
        left.join(" "),
        "नमस्ते दोस्तों आज हम तो फिर बात करेंगे। बैटरी के बारे में शुरू करते हैं।"
    );
}

#[test]
fn removing_words_three_to_five_shifts_the_others_exactly_and_clips_no_word() {
    let p = project();
    let before = words(&p);
    let plan = plan_cut(&p, &before, &[Select::Words { from: 3, to: 5 }], &rules()).unwrap();
    // From a handle after "दोस्तों" to just before "तो", which follows "हम" by only 50 ms.
    assert_eq!(plan.removed.len(), 1);
    assert_eq!(plan.removed[0].source_from, ms(11_380));
    assert_eq!(plan.removed[0].source_to, ms(13_175));
    assert_eq!(plan.removed[0].words, [3, 4, 5]);
    assert_eq!(plan.removed_total, ms(1_795));

    let after = apply(&p, &plan.command).unwrap().project;
    let now = words(&after);
    assert_eq!(now.len(), 15);
    for (old, new) in before[..2].iter().zip(&now[..2]) {
        assert_eq!((new.start, new.end), (old.start, old.end), "{}", old.word);
    }
    for (old, new) in before[5..].iter().zip(&now[2..]) {
        assert_eq!(new.word, old.word);
        assert_eq!(new.number, old.number - 3);
        assert_eq!(new.start, old.start - ms(1_795), "{}", old.word);
        assert_eq!(new.end, old.end - ms(1_795), "{}", old.word);
        // The whole word is still there: its time in the file has not changed.
        assert_eq!(
            (new.source_start, new.source_end),
            (old.source_start, old.source_end)
        );
    }
    assert_eq!(
        after.sequence.total_duration(),
        p.sequence.total_duration() - ms(1_795)
    );
    // Two clips where there was one, the second starting where the cut ends.
    let clips: Vec<_> = after
        .sequence
        .scenes
        .iter()
        .filter_map(|s| s.footage.as_ref().map(|f| (f.source_in, s.duration)))
        .collect();
    assert_eq!(clips, [(ms(10_000), ms(1_380)), (ms(13_175), ms(16_825))]);
}

#[test]
fn a_cut_is_one_edit_and_one_undo_restores_everything() {
    let p = project();
    let plan = plan_cut(
        &p,
        &words(&p),
        &[Select::Fillers, Select::PausesOver(ms(800))],
        &rules(),
    )
    .unwrap();
    let cut = apply(&p, &plan.command).unwrap();
    assert_eq!(
        cut.project.sequence.scenes.len(),
        p.sequence.scenes.len() + 3
    );
    assert!(cut.touches_script);
    let back = apply(&cut.project, &cut.inverse).unwrap().project;
    assert_eq!(
        serde_json::to_string(&back).unwrap(),
        serde_json::to_string(&p).unwrap()
    );
}

#[test]
fn what_cannot_be_cut_is_said() {
    let p = project();
    let plan = |selects: &[Select]| plan_cut(&p, &words(&p), selects, &rules()).map(|_| ());
    assert_eq!(
        plan(&[Select::Words { from: 19, to: 25 }]),
        Err(CutError::NoSuchWords { last: 18 })
    );
    assert_eq!(
        plan(&[Select::Words { from: 5, to: 3 }]),
        Err(CutError::NoSuchWords { last: 18 })
    );
    assert_eq!(
        plan(&[Select::PausesOver(ms(60_000))]),
        Err(CutError::NothingToCut)
    );
    assert_eq!(plan(&[]), Err(CutError::NothingToCut));
    // A project with no heard words at all.
    let silent = seed_project();
    assert_eq!(
        plan_cut(
            &silent,
            &heard_words(&silent, &transcript),
            &[Select::Fillers],
            &rules()
        )
        .map(|_| ()),
        Err(CutError::NoWords)
    );
    // Every word of the only clip: the clip goes, the other scenes stay.
    let all = plan_cut(
        &p,
        &words(&p),
        &[Select::Words { from: 1, to: 18 }],
        &rules(),
    )
    .unwrap();
    let after = apply(&p, &all.command).unwrap().project;
    assert_eq!(after.sequence.scenes.len(), p.sequence.scenes.len() - 1);
    assert!(after.sequence.scenes.iter().all(|s| s.footage.is_none()));
}

#[test]
fn a_recorded_stretch_of_the_marathi_talk_cuts_the_pause_and_keeps_the_words() {
    // Words 1808 to 1825 of the talk heard by whisper-small on 2026-11-16.
    // Times are milliseconds in the file, copied from that run.
    let raw: Vec<(String, i64, i64)> =
        serde_json::from_str(include_str!("fixtures/marathi-talk-pause.json")).unwrap();
    let from = raw[0].1;
    let to = raw.last().unwrap().2;
    let cues: Vec<WordCue> = raw
        .iter()
        .map(|(word, start, end)| WordCue {
            word: word.clone(),
            start: ms(*start),
            end: ms(*end),
        })
        .collect();
    let mut p = project();
    let scene = &mut p.sequence.scenes[1];
    scene.duration = ms(to - from);
    scene.target_duration = ms(to - from);
    let footage = scene.footage.as_mut().unwrap();
    footage.source_in = ms(from);
    footage.source_length = ms(2_315_935);
    let asset = footage.asset.clone();
    let of_asset = |hash: &AssetHash| (hash == &asset).then(|| cues.clone());
    let heard = heard_words(&p, &of_asset);
    assert_eq!(heard.len(), raw.len());
    // The silence between "है" (ends 1_032_060) and the next "तो" (starts
    // 1_043_210) is 11_150 ms. A pause cut keeps an 80 ms handle either side,
    // so it runs from 1_032_140 to 1_043_130. Each "तो" touches a neighbour
    // (the first is inside "यह तो कि"), so neither is a filler.
    assert_eq!(
        plan_cut(&p, &heard, &[Select::Fillers], &rules()).unwrap_err(),
        CutError::NothingToCut
    );
    let plan = plan_cut(
        &p,
        &heard,
        &[Select::PausesOver(ms(800)), Select::Fillers],
        &rules(),
    )
    .unwrap();
    assert_eq!(plan.kept_back, 0);
    assert_eq!(
        plan.removed
            .iter()
            .map(|r| (r.source_from.to_millis(), r.source_to.to_millis()))
            .collect::<Vec<_>>(),
        [(1_032_140, 1_043_130)]
    );
    let after = apply(&p, &plan.command).unwrap().project;
    let left: Vec<String> = heard_words(&after, &of_asset)
        .into_iter()
        .map(|w| w.word)
        .collect();
    assert_eq!(left.iter().filter(|w| *w == "तो").count(), 2);
}
