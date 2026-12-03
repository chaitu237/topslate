//! The Studio screen's timeline, as data (E16b): which rows a project has, and where each block
//! sits. No window and no media: the rows come from the project alone.

use topslate_app::timeline::{RowKind, timeline};
use topslate_core::testing::{fake_hash, seed_project, seed_project_with_media};
use topslate_core::{Clip, ClipId, Flicks, Track, TrackId, TrackKind};

#[test]
fn the_scenes_row_has_one_block_a_scene_and_the_blocks_meet_end_to_start() {
    let project = seed_project_with_media();
    let t = timeline(&project);
    let scenes = t.rows.iter().find(|r| r.kind == RowKind::Scenes).unwrap();
    assert_eq!(scenes.clips.len(), project.sequence.scenes.len());
    let mut at = 0;
    for (i, clip) in scenes.clips.iter().enumerate() {
        assert_eq!(
            clip.start_millis, at,
            "block {i} starts where the one before ends"
        );
        assert_eq!(clip.scene, Some(i));
        assert!(clip.millis > 0);
        assert_eq!(clip.label, project.sequence.scenes[i].title);
        at += clip.millis;
    }
    assert_eq!(
        t.millis, at,
        "the timeline is as long as the scenes together"
    );
    assert_eq!(t.millis, project.sequence.total_duration().to_millis());
}

#[test]
fn a_scene_with_a_voice_has_a_voice_block_the_length_of_the_scene() {
    let project = seed_project_with_media();
    let t = timeline(&project);
    let voice = t.rows.iter().find(|r| r.kind == RowKind::Voice).unwrap();
    assert_eq!(voice.clips.len(), project.sequence.scenes.len());
    for (clip, scene) in voice.clips.iter().zip(&project.sequence.scenes) {
        assert_eq!(clip.millis, scene.duration.to_millis());
    }
}

#[test]
fn a_project_with_no_voices_has_no_voice_row_and_an_empty_one_is_not_drawn() {
    let project = seed_project();
    let t = timeline(&project);
    assert!(t.rows.iter().all(|r| !r.clips.is_empty()), "{:?}", t.rows);
    assert!(t.rows.iter().any(|r| r.kind == RowKind::Scenes));
    assert!(t.rows.iter().all(|r| r.kind != RowKind::Voice));
}

#[test]
fn music_and_other_sound_on_a_track_is_a_row_with_its_own_start_and_length() {
    let mut project = seed_project_with_media();
    project.sequence.tracks.push(Track {
        id: TrackId::new("music"),
        kind: TrackKind::Audio,
        clips: vec![Clip {
            id: ClipId::new("c1"),
            asset: fake_hash(40),
            start: Flicks::from_millis(500),
            duration: Flicks::from_millis(2_000),
            source_in: Flicks::ZERO,
            gain_millibel: 0,
            fade_in: Flicks::ZERO,
            fade_out: Flicks::ZERO,
        }],
    });
    let t = timeline(&project);
    let music = t.rows.iter().find(|r| r.kind == RowKind::Sound).unwrap();
    assert_eq!(music.clips.len(), 1);
    assert_eq!(music.clips[0].start_millis, 500);
    assert_eq!(music.clips[0].millis, 2_000);
    assert_eq!(music.clips[0].scene, None);
    // The clip's internal id (`c1`) is not a name a person should read; the screen names it by its row.
    assert!(
        music.clips[0].label.is_empty(),
        "{:?}",
        music.clips[0].label
    );
}

#[test]
fn two_sound_tracks_are_two_rows() {
    let mut project = seed_project_with_media();
    for (n, id) in ["music", "effects"].into_iter().enumerate() {
        project.sequence.tracks.push(Track {
            id: TrackId::new(id),
            kind: TrackKind::Audio,
            clips: vec![Clip {
                id: ClipId::new(format!("c{n}")),
                asset: fake_hash(40 + n as u8),
                start: Flicks::ZERO,
                duration: Flicks::from_millis(1_000),
                source_in: Flicks::ZERO,
                gain_millibel: 0,
                fade_in: Flicks::ZERO,
                fade_out: Flicks::ZERO,
            }],
        });
    }
    let t = timeline(&project);
    assert_eq!(
        t.rows.iter().filter(|r| r.kind == RowKind::Sound).count(),
        2
    );
}

#[test]
fn a_block_that_runs_past_the_end_still_counts_toward_the_length() {
    let mut project = seed_project_with_media();
    let total = project.sequence.total_duration();
    project.sequence.tracks.push(Track {
        id: TrackId::new("music"),
        kind: TrackKind::Audio,
        clips: vec![Clip {
            id: ClipId::new("c1"),
            asset: fake_hash(40),
            start: total,
            duration: Flicks::from_millis(1_000),
            source_in: Flicks::ZERO,
            gain_millibel: 0,
            fade_in: Flicks::ZERO,
            fade_out: Flicks::ZERO,
        }],
    });
    let t = timeline(&project);
    assert_eq!(t.millis, total.to_millis() + 1_000);
}

#[test]
fn the_words_heard_in_each_voice_are_a_captions_row_at_their_times_in_the_video() {
    use std::collections::BTreeMap;
    use topslate_core::WordCue;
    let project = seed_project_with_media();
    let second = &project.sequence.scenes[1];
    let start = project.sequence.scene_start(1).to_millis();
    let mut cues = BTreeMap::new();
    cues.insert(
        second.id.clone(),
        vec![
            WordCue {
                word: "Chai".into(),
                start: Flicks::from_millis(100),
                end: Flicks::from_millis(400),
            },
            WordCue {
                word: "dawn".into(),
                start: Flicks::from_millis(500),
                end: Flicks::from_millis(900),
            },
        ],
    );
    let t = topslate_app::timeline::with_words(timeline(&project), &project, &cues);
    let words = t.rows.iter().find(|r| r.kind == RowKind::Captions).unwrap();
    let labels: Vec<&str> = words.clips.iter().map(|c| c.label.as_str()).collect();
    assert_eq!(labels, ["Chai", "dawn"]);
    assert_eq!(words.clips[0].start_millis, start + 100);
    assert_eq!(words.clips[0].millis, 300);
    assert_eq!(words.clips[1].scene, Some(1), "a word belongs to its scene");
    // With no words heard, there is no captions row.
    let none = topslate_app::timeline::with_words(timeline(&project), &project, &BTreeMap::new());
    assert!(none.rows.iter().all(|r| r.kind != RowKind::Captions));
}
