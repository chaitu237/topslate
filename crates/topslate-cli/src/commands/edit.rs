//! `edit`, `undo` and `redo`: cutting on the command line.
//!
//! Each edit is one of the project's own commands, kept in its history, so
//! every one can be taken back. A change made by hand to the spec file is
//! taken in first, so an edit never works on an older script than the file shows.

use std::path::Path;

use topslate_core::{Command, EditError, Flicks, Fps, Project, SceneId};
use topslate_store::{ProjectStore, SpecStatus, StoreError};

use crate::args::EditAction;
use crate::output::{Failure, print_json, seconds};

/// A length or a position: seconds (`2.5`, `2.5s`) or frames (`48f`).
#[derive(Copy, Clone, Debug, PartialEq)]
enum Time {
    Millis(i64),
    Frames(i64),
}

fn parse_time(text: &str) -> Result<Time, Failure> {
    let wrong = || {
        Failure::Usage(format!(
            "`{text}` is not a time. Give seconds (`2.5` or `2.5s`) or frames (`48f`); a minus sign means earlier or shorter."
        ))
    };
    let text = text.trim();
    if let Some(frames) = text.strip_suffix('f') {
        return frames.parse().map(Time::Frames).map_err(|_| wrong());
    }
    let value: f64 = text
        .strip_suffix('s')
        .unwrap_or(text)
        .parse()
        .map_err(|_| wrong())?;
    if !value.is_finite() || value.abs() > 1e7 {
        return Err(wrong());
    }
    Ok(Time::Millis((value * 1_000.0).round() as i64))
}

fn flicks(time: Time, fps: Fps) -> Flicks {
    match time {
        Time::Millis(ms) => Flicks::from_millis(ms),
        Time::Frames(frames) => Flicks::from_frames(frames, fps),
    }
}

fn open(dir: &Path) -> Result<ProjectStore, Failure> {
    let mut store = ProjectStore::open(dir).map_err(|e| match e {
        StoreError::NotAProject(path) => {
            Failure::Usage(format!("`{}` is not a project folder.", path.display()))
        }
        other => Failure::Failed(other.to_string()),
    })?;
    match store.spec_status().map_err(failed)? {
        SpecStatus::ChangedOnDisk => {
            store.apply_spec_from_disk().map_err(|e| {
                Failure::Usage(format!(
                    "The spec file in the project cannot be used, so nothing was changed: {e}"
                ))
            })?;
        }
        SpecStatus::InvalidOnDisk(reason) => {
            return Err(Failure::Usage(format!(
                "The spec file in the project cannot be used, so nothing was changed: {reason}"
            )));
        }
        SpecStatus::InSync | SpecStatus::Missing => {}
    }
    Ok(store)
}

fn failed(e: StoreError) -> Failure {
    Failure::Failed(e.to_string())
}

/// Two ids for the halves of a split that no scene has yet.
fn halves(project: &Project, original: &SceneId) -> (SceneId, SceneId) {
    let taken = |id: &str| project.sequence.scenes.iter().any(|s| s.id.as_str() == id);
    let mut round = 1;
    loop {
        let tail = if round == 1 {
            String::new()
        } else {
            round.to_string()
        };
        let (a, b) = (
            format!("{}_a{tail}", original.as_str()),
            format!("{}_b{tail}", original.as_str()),
        );
        if !taken(&a) && !taken(&b) {
            return (SceneId::new(a), SceneId::new(b));
        }
        round += 1;
    }
}

/// The edit as one of the project's commands, and what to say when it is done.
fn command(action: &EditAction, project: &Project) -> Result<(Command, String), Failure> {
    let fps = project.fps;
    let by = |text: &str| parse_time(text).map(|t| flicks(t, fps));
    Ok(match action {
        EditAction::Split { at } => {
            let at = by(at)?;
            let (index, _) = project.sequence.scene_at(at).ok_or_else(|| {
                Failure::Usage(format!(
                    "{} is outside the video, which is {} long.",
                    seconds(at),
                    seconds(project.sequence.total_duration())
                ))
            })?;
            let original = project.sequence.scenes[index].id.clone();
            let (left_id, right_id) = halves(project, &original);
            let said = format!(
                "Cut `{original}` at {} into `{left_id}` and `{right_id}`.",
                seconds(at)
            );
            (
                Command::SplitScene {
                    at,
                    left_id,
                    right_id,
                },
                said,
            )
        }
        EditAction::Trim {
            scene,
            by: amount,
            head,
        } => {
            let delta = by(amount)?;
            let scene = SceneId::new(scene.clone());
            if *head {
                (
                    Command::TrimSceneHead {
                        scene: scene.clone(),
                        delta,
                    },
                    format!("Moved the start of `{scene}`."),
                )
            } else {
                (
                    Command::TrimScene {
                        scene: scene.clone(),
                        delta,
                    },
                    format!("Moved the end of `{scene}`."),
                )
            }
        }
        EditAction::Roll { scene, by: amount } => (
            Command::RollEdit {
                left: SceneId::new(scene.clone()),
                delta: by(amount)?,
            },
            format!("Moved the cut after `{scene}`."),
        ),
        EditAction::Slip { scene, by: amount } => (
            Command::SlipScene {
                scene: SceneId::new(scene.clone()),
                delta: by(amount)?,
            },
            format!("`{scene}` now shows a different part of its video."),
        ),
        EditAction::Delete { scene } => (
            Command::DeleteScene {
                scene: SceneId::new(scene.clone()),
            },
            format!("Deleted `{scene}`."),
        ),
        EditAction::Move { scene, to } => (
            Command::MoveScene {
                scene: SceneId::new(scene.clone()),
                to_index: to.saturating_sub(1),
            },
            format!("Moved `{scene}` to position {to}."),
        ),
    })
}

/// Why an edit was not made, in plain words.
fn refusal(e: EditError) -> Failure {
    let more = match e {
        EditError::OutsideFootage => {
            " The clip must start and end inside the video it comes from; `topslate assets` shows how long each video is."
        }
        EditError::NotFootage => " Only a scene that is a clip of an imported video can slip.",
        EditError::NoChange => " Nothing was changed.",
        EditError::IndexOutOfRange => " Positions count from 1 to the number of scenes.",
        _ => "",
    };
    Failure::Usage(format!("The edit was not made: {e}.{more}"))
}

fn seconds_of(time: Flicks) -> f64 {
    time.to_millis() as f64 / 1_000.0
}

fn report(json: bool, store: &ProjectStore, said: &str) {
    let project = store.project();
    if json {
        let scenes: Vec<serde_json::Value> = project
            .sequence
            .scenes
            .iter()
            .enumerate()
            .map(|(index, scene)| {
                serde_json::json!({
                    "id": scene.id.as_str(),
                    "title": scene.title,
                    "start": seconds_of(project.sequence.scene_start(index)),
                    "seconds": seconds_of(scene.duration),
                    "footage": scene.footage.as_ref().map(|f| serde_json::json!({
                        "file": f.file,
                        "in": seconds_of(f.source_in),
                        "out": seconds_of(f.source_in + scene.duration),
                    })),
                })
            })
            .collect();
        print_json(&serde_json::json!({
            "done": said,
            "scenes": scenes,
            "seconds": seconds_of(project.sequence.total_duration()),
            "can_undo": store.can_undo(),
            "can_redo": store.can_redo(),
        }));
        return;
    }
    println!("{said}");
    for (index, scene) in project.sequence.scenes.iter().enumerate() {
        let clip = scene.footage.as_ref().map_or(String::new(), |f| {
            format!(
                "  {} from {} to {}",
                f.file,
                seconds(f.source_in),
                seconds(f.source_in + scene.duration)
            )
        });
        println!(
            "{:>3}. {}  starts {}, lasts {}{clip}",
            index + 1,
            scene.id,
            seconds(project.sequence.scene_start(index)),
            seconds(scene.duration)
        );
    }
    println!(
        "The video is {} long. Take this back with: topslate undo {}",
        seconds(project.sequence.total_duration()),
        store.dir().display()
    );
}

pub fn edit(json: bool, dir: &Path, action: &EditAction) -> Result<(), Failure> {
    let mut store = open(dir)?;
    let (command, said) = command(action, store.project())?;
    let revision = store.revision();
    match store.apply(command, revision) {
        Ok(_) => {}
        Err(StoreError::Edit(e)) => return Err(refusal(e)),
        Err(e) => return Err(failed(e)),
    }
    report(json, &store, &said);
    Ok(())
}

pub fn undo(json: bool, dir: &Path) -> Result<(), Failure> {
    let mut store = open(dir)?;
    if !store.undo().map_err(failed)? {
        return Err(Failure::Usage(
            "There is nothing to undo: no edit has been made, or every edit is already taken back."
                .to_string(),
        ));
    }
    report(json, &store, "Took back the last edit.");
    Ok(())
}

pub fn redo(json: bool, dir: &Path) -> Result<(), Failure> {
    let mut store = open(dir)?;
    if !store.redo().map_err(failed)? {
        return Err(Failure::Usage(
            "There is nothing to redo: no edit has been taken back.".to_string(),
        ));
    }
    report(json, &store, "Made the edit again.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_seconds_or_frames() {
        assert_eq!(parse_time("2.5").ok(), Some(Time::Millis(2_500)));
        assert_eq!(parse_time("2.5s").ok(), Some(Time::Millis(2_500)));
        assert_eq!(parse_time("-0.04").ok(), Some(Time::Millis(-40)));
        assert_eq!(parse_time("48f").ok(), Some(Time::Frames(48)));
        assert_eq!(parse_time("-3f").ok(), Some(Time::Frames(-3)));
        for bad in ["", "soon", "1.5f", "2m", "nan", "1e99"] {
            assert!(parse_time(bad).is_err(), "{bad}");
        }
        assert_eq!(
            flicks(Time::Frames(48), Fps::F24),
            Flicks::from_millis(2_000)
        );
    }
}
