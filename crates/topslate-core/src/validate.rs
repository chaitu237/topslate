//! Problems a project can have.

use std::collections::HashSet;

use serde::Serialize;

use crate::captions::{ReadingRates, read_time};
use crate::ids::SceneId;
use crate::model::{MAX_SCENE_DURATION, MIN_SCENE_DURATION, Project};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    /// Worth showing; does not stop anything.
    Warning,
    /// The project cannot be rendered or published like this.
    Blocking,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProblemKind {
    EmptySequence,
    DuplicateId,
    SceneDurationOutOfRange,
    NarrationTooFast,
    MarkerOutOfRange,
    TrackClipsOverlap,
    /// A scene has no picture to show.
    MissingPicture,
    /// A scene has narration but no voice recording.
    MissingVoice,
    /// A scene's voice was recorded from different words than its narration now has.
    StaleVoice,
    /// A scene's narration or callout has characters no bundled font can draw.
    UndrawableText,
    /// A scene ends before its voice does, so the voice would be cut off.
    VoiceLongerThanScene,
    /// A scene goes on for a long time after its voice has finished.
    LongSilence,
    /// A picture, voice or music file the project uses is no longer on disk.
    MissingFile,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub severity: Severity,
    pub kind: ProblemKind,
    pub scene: Option<SceneId>,
    /// A plain sentence that can be shown as it is.
    pub message: String,
}

/// Everything wrong with `project`, most serious kinds first within each scene, with the reading
/// rate of 23.5 characters a second for every script.
pub fn validate(project: &Project) -> Vec<Problem> {
    validate_with(project, &ReadingRates::default())
}

/// As `validate`, with each scene's narration timed at the rate for its script.
pub fn validate_with(project: &Project, rates: &ReadingRates) -> Vec<Problem> {
    let mut problems = Vec::new();
    let sequence = &project.sequence;

    if sequence.scenes.is_empty() {
        problems.push(Problem {
            severity: Severity::Blocking,
            kind: ProblemKind::EmptySequence,
            scene: None,
            message: "The project has no scenes.".to_string(),
        });
    }

    let mut seen_scenes = HashSet::new();
    for scene in &sequence.scenes {
        if !seen_scenes.insert(scene.id.as_str()) {
            problems.push(Problem {
                severity: Severity::Blocking,
                kind: ProblemKind::DuplicateId,
                scene: Some(scene.id.clone()),
                message: format!("Two scenes share the id \"{}\".", scene.id),
            });
        }
        if scene.duration < MIN_SCENE_DURATION || scene.duration > MAX_SCENE_DURATION {
            problems.push(Problem {
                severity: Severity::Blocking,
                kind: ProblemKind::SceneDurationOutOfRange,
                scene: Some(scene.id.clone()),
                message: format!(
                    "\"{}\" must last between 1.2 and 600 seconds; it lasts {}.",
                    scene.title,
                    seconds(scene.duration.to_millis())
                ),
            });
        }
        if scene.picture.is_none() && scene.footage.is_none() {
            problems.push(Problem {
                severity: Severity::Blocking,
                kind: ProblemKind::MissingPicture,
                scene: Some(scene.id.clone()),
                message: format!("\"{}\" has no picture yet.", scene.title),
            });
        }
        if scene.voice.is_none() && scene.footage.is_none() && !scene.narration.trim().is_empty() {
            problems.push(Problem {
                severity: Severity::Blocking,
                kind: ProblemKind::MissingVoice,
                scene: Some(scene.id.clone()),
                message: format!("\"{}\" has narration but no voice yet.", scene.title),
            });
        }
        if !scene.narration.trim().is_empty() {
            let timed = read_time(&scene.narration, scene.callout.as_deref(), rates);
            let needed = timed.needed;
            if scene.duration < needed {
                let note = if timed.fell_back {
                    format!(
                        " (No reading speed is set for {} captions, so the speed for Latin letters was used.)",
                        timed.script.title()
                    )
                } else {
                    String::new()
                };
                problems.push(Problem {
                    severity: Severity::Warning,
                    kind: ProblemKind::NarrationTooFast,
                    scene: Some(scene.id.clone()),
                    message: format!(
                        "\"{}\" lasts {} but its narration needs about {} to follow.{note}",
                        scene.title,
                        seconds(scene.duration.to_millis()),
                        seconds(needed.to_millis())
                    ),
                });
            }
        }
    }

    let total = sequence.total_duration();
    let mut seen_markers = HashSet::new();
    for marker in &sequence.markers {
        if !seen_markers.insert(marker.id.as_str()) {
            problems.push(Problem {
                severity: Severity::Blocking,
                kind: ProblemKind::DuplicateId,
                scene: None,
                message: format!("Two markers share the id \"{}\".", marker.id),
            });
        }
        if marker.at > total {
            problems.push(Problem {
                severity: Severity::Warning,
                kind: ProblemKind::MarkerOutOfRange,
                scene: None,
                message: format!(
                    "The marker \"{}\" sits after the end of the video.",
                    marker.label
                ),
            });
        }
    }

    for track in &sequence.tracks {
        let mut clips: Vec<_> = track.clips.iter().collect();
        clips.sort_by_key(|c| c.start);
        if clips
            .windows(2)
            .any(|pair| pair[1].start < pair[0].start + pair[0].duration)
        {
            problems.push(Problem {
                severity: Severity::Warning,
                kind: ProblemKind::TrackClipsOverlap,
                scene: None,
                message: format!("Clips overlap on track \"{}\".", track.id),
            });
        }
    }

    problems
}

/// Milliseconds as seconds with one decimal, for messages.
fn seconds(ms: i64) -> String {
    let tenths = (ms + 50) / 100;
    format!("{}.{} s", tenths / 10, tenths % 10)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{MIN_SCENE_DURATION, Marker, MarkerCategory};
    use crate::testing::{seed_project, seed_project_with_media};
    use crate::{Flicks, MarkerId};

    #[test]
    fn seed_project_has_no_blocking_problems() {
        assert!(
            validate(&seed_project_with_media())
                .iter()
                .all(|p| p.severity == Severity::Warning)
        );
    }

    #[test]
    fn a_project_with_room_to_read_is_clean() {
        let mut p = seed_project_with_media();
        for scene in &mut p.sequence.scenes {
            scene.duration = Flicks::from_millis(8_000);
        }
        assert_eq!(validate(&p), vec![]);
    }

    #[test]
    fn fast_narration_and_stray_marker_are_warnings() {
        let mut p = seed_project();
        p.sequence.scenes[0].duration = MIN_SCENE_DURATION;
        p.sequence.markers.push(Marker {
            id: MarkerId::new("m"),
            label: "late".into(),
            at: Flicks::from_millis(999_000),
            category: MarkerCategory::Cta,
        });
        let kinds: Vec<_> = validate(&p)
            .into_iter()
            .map(|x| (x.kind, x.severity))
            .collect();
        assert!(kinds.contains(&(ProblemKind::NarrationTooFast, Severity::Warning)));
        assert!(kinds.contains(&(ProblemKind::MarkerOutOfRange, Severity::Warning)));
    }

    #[test]
    fn a_silent_short_scene_is_not_called_too_fast() {
        let mut p = seed_project_with_media();
        for scene in &mut p.sequence.scenes {
            scene.duration = Flicks::from_millis(8_000);
        }
        p.sequence.scenes[0].narration = "  ".into();
        p.sequence.scenes[0].voice = None;
        p.sequence.scenes[0].duration = MIN_SCENE_DURATION;
        assert_eq!(validate(&p), vec![]);
    }

    #[test]
    fn empty_sequence_blocks() {
        let mut p = seed_project();
        p.sequence.scenes.clear();
        assert!(
            validate(&p)
                .iter()
                .any(|x| x.kind == ProblemKind::EmptySequence && x.severity == Severity::Blocking)
        );
    }

    #[test]
    fn duplicate_ids_and_bad_durations_block() {
        let mut p = seed_project();
        p.sequence.scenes[1].id = p.sequence.scenes[0].id.clone();
        p.sequence.scenes[2].duration = Flicks::from_millis(100);
        let kinds: Vec<_> = validate(&p)
            .into_iter()
            .map(|x| (x.kind, x.severity))
            .collect();
        assert!(kinds.contains(&(ProblemKind::DuplicateId, Severity::Blocking)));
        assert!(kinds.contains(&(ProblemKind::SceneDurationOutOfRange, Severity::Blocking)));
    }
}

#[cfg(test)]
mod reading_tests {
    use super::*;
    use crate::captions::Script;
    use crate::testing;

    fn too_fast(project: &Project, rates: &ReadingRates) -> Vec<String> {
        validate_with(project, rates)
            .into_iter()
            .filter(|p| p.kind == ProblemKind::NarrationTooFast)
            .map(|p| p.message)
            .collect()
    }

    fn one_scene(narration: &str, seconds: i64) -> Project {
        let mut project = testing::seed_project();
        project.sequence.scenes.truncate(1);
        let scene = &mut project.sequence.scenes[0];
        scene.narration = narration.to_string();
        scene.callout = None;
        scene.duration = crate::time::Flicks::from_millis(seconds * 1_000);
        project
    }

    #[test]
    fn a_hindi_caption_too_fast_at_the_devanagari_rate_but_fine_at_the_latin_rate_is_reported() {
        // 59 visible characters: 2.5 s at 23.5 a second, 3.9 s at 15 a second. The scene lasts 3 s.
        let project = one_scene(
            "आज हर लिथियम आयन बैटरी अपने आयनों को एक ज्वलनशील तरल से गुज़ारती है",
            3,
        );
        let latin_only = ReadingRates::default();
        assert!(too_fast(&project, &latin_only).is_empty());
        let rates = ReadingRates {
            others: vec![(Script::Devanagari, 15.0)],
            ..ReadingRates::default()
        };
        let found = too_fast(&project, &rates);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(!found[0].contains("No reading speed"), "{}", found[0]);
        // The old entry point keeps the old rate.
        assert!(too_fast(&project, &ReadingRates::default()).is_empty());
        assert!(
            validate(&project)
                .iter()
                .all(|p| p.kind != ProblemKind::NarrationTooFast)
        );
    }

    #[test]
    fn a_script_with_no_rate_of_its_own_falls_back_to_the_latin_rate_and_says_so() {
        let tamil = "லித்தியம் அயன் பேட்டரி ஒவ்வொன்றும் தனது அயனிகளை எரியக்கூடிய திரவத்தின் வழியாக கொண்டு செல்கிறது இன்று";
        let project = one_scene(tamil, 2);
        let rates = ReadingRates {
            others: vec![(Script::Devanagari, 15.0)],
            ..ReadingRates::default()
        };
        let found = too_fast(&project, &rates);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].contains("No reading speed is set for Tamil captions, so the speed for Latin letters was used"),
            "{}",
            found[0]
        );
    }
}
