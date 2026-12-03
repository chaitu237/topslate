//! What changed between two versions of a project.

use std::collections::HashMap;

use crate::model::Project;
use crate::time::Flicks;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectDiff {
    pub added_scenes: usize,
    pub removed_scenes: usize,
    pub camera_changes: usize,
    pub narration_changes: usize,
    pub duration_delta: Flicks,
}

/// Compares scenes by id: which appeared, which went, and which kept their id
/// but changed camera or narration.
pub fn diff(base: &Project, current: &Project) -> ProjectDiff {
    let before: HashMap<&str, _> = base
        .sequence
        .scenes
        .iter()
        .map(|s| (s.id.as_str(), s))
        .collect();
    let after: HashMap<&str, _> = current
        .sequence
        .scenes
        .iter()
        .map(|s| (s.id.as_str(), s))
        .collect();

    let mut out = ProjectDiff {
        added_scenes: 0,
        removed_scenes: before.keys().filter(|id| !after.contains_key(*id)).count(),
        camera_changes: 0,
        narration_changes: 0,
        duration_delta: current.sequence.total_duration() - base.sequence.total_duration(),
    };
    for (id, scene) in &after {
        match before.get(id) {
            None => out.added_scenes += 1,
            Some(previous) => {
                if previous.camera_rig != scene.camera_rig {
                    out.camera_changes += 1;
                }
                if previous.narration != scene.narration {
                    out.narration_changes += 1;
                }
            }
        }
    }
    out
}

impl ProjectDiff {
    /// One line such as `+2 scenes · 1 camera change · +1.5s`.
    pub fn summary(&self) -> String {
        let plural = |n: usize| if n == 1 { "" } else { "s" };
        let mut parts = Vec::new();
        if self.added_scenes > 0 {
            parts.push(format!(
                "+{} scene{}",
                self.added_scenes,
                plural(self.added_scenes)
            ));
        }
        if self.removed_scenes > 0 {
            parts.push(format!(
                "-{} scene{}",
                self.removed_scenes,
                plural(self.removed_scenes)
            ));
        }
        if self.camera_changes > 0 {
            parts.push(format!(
                "{} camera change{}",
                self.camera_changes,
                plural(self.camera_changes)
            ));
        }
        if self.narration_changes > 0 {
            parts.push(format!(
                "{} script edit{}",
                self.narration_changes,
                plural(self.narration_changes)
            ));
        }
        let ms = self.duration_delta.to_millis();
        if ms.abs() >= 50 {
            let tenths = (ms.abs() + 50) / 100;
            let sign = if ms > 0 { '+' } else { '-' };
            parts.push(format!("{sign}{}.{}s", tenths / 10, tenths % 10));
        }
        if parts.is_empty() {
            "No changes".to_string()
        } else {
            parts.join(" · ")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::seed_project;
    use crate::{Command, Flicks, SceneId, apply};

    #[test]
    fn diff_counts_scenes_cameras_and_duration() {
        let base = seed_project();
        let s = apply(
            &base,
            &Command::SplitScene {
                at: Flicks::from_millis(3_000),
                left_id: SceneId::new("a"),
                right_id: SceneId::new("b"),
            },
        )
        .unwrap()
        .project;
        let t = apply(
            &s,
            &Command::TrimScene {
                scene: SceneId::new("a"),
                delta: Flicks::from_millis(1_500),
            },
        )
        .unwrap()
        .project;
        let c = apply(
            &t,
            &Command::SetCamera {
                scene: SceneId::new("scene_02"),
                camera_rig: "birds_eye_18mm".into(),
            },
        )
        .unwrap()
        .project;
        let d = diff(&base, &c);
        assert_eq!(
            (
                d.added_scenes,
                d.removed_scenes,
                d.camera_changes,
                d.narration_changes
            ),
            (2, 1, 1, 0)
        );
        assert_eq!(d.duration_delta, Flicks::from_millis(1_500));
        assert_eq!(
            d.summary(),
            "+2 scenes · -1 scene · 1 camera change · +1.5s"
        );
        assert_eq!(diff(&base, &base).summary(), "No changes");
    }

    #[test]
    fn summary_counts_script_edits_and_shorter_cuts() {
        let base = seed_project();
        let mut current = base.clone();
        current.sequence.scenes[0].narration = "Changed.".into();
        current.sequence.scenes[1].narration = "Also changed.".into();
        current.sequence.scenes[2].duration = Flicks::from_millis(3_740);
        assert_eq!(diff(&base, &current).summary(), "2 script edits · -2.3s");
    }

    #[test]
    fn tiny_duration_changes_are_left_out_of_the_summary() {
        let base = seed_project();
        let mut current = base.clone();
        current.sequence.scenes[0].duration = Flicks::from_millis(6_049);
        assert_eq!(diff(&base, &current).summary(), "No changes");
    }
}
