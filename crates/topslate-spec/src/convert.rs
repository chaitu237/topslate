//! Moving between the spec file and the project.
//!
//! This is the only place a floating-point duration from the file becomes
//! exact time, and the only place exact time is written back as seconds.

use topslate_core::{
    Aspect, AssetHash, Command, Flicks, Footage, Fps, Project, Scene, SceneId, Sequence,
};

use crate::document::{FootageSpec, SceneSpec, SpecError, VideoSpec};

/// Finds an imported video by the name a spec uses for it: its stored file and
/// its length, or why it cannot be used. The project supplies this; the spec
/// itself never touches the disk.
pub type FootageFiles<'a> = &'a dyn Fn(&str) -> Result<(AssetHash, Flicks), String>;

/// A project with no imported videos, as when it is first made.
pub fn no_files(name: &str) -> Result<(AssetHash, Flicks), String> {
    Err(format!(
        "`{name}` is not in the project; add it with `topslate import`"
    ))
}

fn to_flicks(seconds: f64) -> Flicks {
    Flicks::from_millis((seconds * 1_000.0).round() as i64)
}

fn to_seconds(duration: Flicks) -> f64 {
    duration.to_millis() as f64 / 1_000.0
}

fn aspect_from(text: &str) -> Aspect {
    if text.trim() == "9:16" {
        Aspect::Vertical
    } else {
        Aspect::Landscape
    }
}

fn aspect_text(aspect: Aspect) -> &'static str {
    match aspect {
        Aspect::Landscape => "16:9",
        Aspect::Vertical => "9:16",
    }
}

/// Builds a scene from its spec entry. A scene the project already has keeps
/// what only the project knows: how long it plays, its media, its voice lead.
fn scene_from(
    spec: &SceneSpec,
    existing: Option<&Scene>,
    files: FootageFiles,
) -> Result<Scene, SpecError> {
    if let Some(footage) = &spec.footage {
        return footage_scene(spec, footage, files).map_err(|reason| SpecError::BadFootage {
            scene: spec.id.clone(),
            reason,
        });
    }
    let target = to_flicks(spec.duration_sec);
    Ok(Scene {
        id: SceneId::new(spec.id.clone()),
        title: spec.title.clone(),
        narration: spec.narration.clone(),
        duration: existing.map_or(target, |s| s.duration),
        target_duration: target,
        camera_rig: spec.camera_rig.clone(),
        style: spec.opuscar_style.clone(),
        callout: spec.data_callout.clone(),
        picture: existing.and_then(|s| s.picture.clone()),
        voice: existing.and_then(|s| s.voice.clone()),
        j_cut_lead: existing.map_or(Flicks::ZERO, |s| s.j_cut_lead),
        footage: None,
    })
}

/// A scene that is a clip of an imported video. It lasts from its in point to
/// its out point, and carries no made picture or voice.
fn footage_scene(
    spec: &SceneSpec,
    footage: &FootageSpec,
    files: FootageFiles,
) -> Result<Scene, String> {
    let (asset, length) = files(&footage.file)?;
    let (start, end) = (to_flicks(footage.in_sec), to_flicks(footage.out_sec));
    if end > length {
        return Err(format!(
            "the out point ({} s) is past the end of `{}`, which is {:.1} s long",
            footage.out_sec,
            footage.file,
            to_seconds(length)
        ));
    }
    let duration = Flicks(end.0 - start.0);
    Ok(Scene {
        id: SceneId::new(spec.id.clone()),
        title: spec.title.clone(),
        narration: spec.narration.clone(),
        duration,
        target_duration: duration,
        camera_rig: spec.camera_rig.clone(),
        style: spec.opuscar_style.clone(),
        callout: spec.data_callout.clone(),
        picture: None,
        voice: None,
        j_cut_lead: Flicks::ZERO,
        footage: Some(Footage {
            file: footage.file.clone(),
            asset,
            source_in: start,
            source_length: length,
            reframe: footage
                .reframe
                .iter()
                .map(|pin| topslate_core::reframe::ReframeKey {
                    at: to_flicks(pin.at),
                    x: (pin.x * 1_000.0).round().clamp(0.0, 1_000.0) as u16,
                })
                .collect(),
        }),
    })
}

impl VideoSpec {
    fn fps(&self) -> Fps {
        // Parsing has already rejected unsupported rates; 24 covers a spec
        // that was changed in memory afterwards.
        Fps::from_i64(i64::from(self.front.render.fps)).unwrap_or(Fps::F24)
    }

    /// A fresh project holding this spec's script and nothing else. A scene
    /// that is footage needs its video to be found through `files`.
    pub fn new_project(&self, files: FootageFiles) -> Result<Project, SpecError> {
        Ok(Project {
            id: self.front.project_id.clone(),
            title: self.front.title.clone(),
            fps: self.fps(),
            aspect: aspect_from(&self.front.render.primary_aspect_ratio),
            sequence: Sequence {
                scenes: self
                    .front
                    .scenes
                    .iter()
                    .map(|s| scene_from(s, None, files))
                    .collect::<Result<_, _>>()?,
                markers: Vec::new(),
                tracks: Vec::new(),
            },
        })
    }

    /// The edit that brings `current` in line with this spec's script.
    pub fn to_replace_script(
        &self,
        current: &Project,
        files: FootageFiles,
    ) -> Result<Command, SpecError> {
        let scenes = self
            .front
            .scenes
            .iter()
            .map(|spec| {
                let existing = current
                    .sequence
                    .scenes
                    .iter()
                    .find(|s| s.id.as_str() == spec.id);
                scene_from(spec, existing, files)
            })
            .collect::<Result<_, _>>()?;
        Ok(Command::ReplaceScript {
            title: self.front.title.clone(),
            fps: self.fps(),
            aspect: aspect_from(&self.front.render.primary_aspect_ratio),
            scenes,
        })
    }

    /// Writes the project's script back into this spec. Everything the
    /// project does not own (approval, schedule, platforms, unknown keys,
    /// the body) is left as it is.
    pub fn update_from_project(&mut self, project: &Project) {
        self.front.title = project.title.clone();
        self.front.render.fps = project.fps.as_i64() as u32;
        self.front.render.primary_aspect_ratio = aspect_text(project.aspect).to_string();
        self.front.scenes = project
            .sequence
            .scenes
            .iter()
            .map(|scene| {
                // The file holds whole milliseconds. A clip's in and out points are rounded
                // first and its length is what lies between them, so the three always agree
                // (rounding the length on its own can differ from them by a millisecond).
                let clip = scene.footage.as_ref().map(|footage| {
                    let from = footage.source_in.to_millis();
                    let to = (footage.source_in + scene.duration).to_millis();
                    (footage, from, to)
                });
                SceneSpec {
                    id: scene.id.as_str().to_string(),
                    title: scene.title.clone(),
                    duration_sec: match &clip {
                        Some((_, from, to)) => (to - from) as f64 / 1_000.0,
                        None => to_seconds(scene.target_duration),
                    },
                    camera_rig: scene.camera_rig.clone(),
                    opuscar_style: scene.style.clone(),
                    narration: scene.narration.clone(),
                    data_callout: scene.callout.clone(),
                    footage: clip.map(|(footage, from, to)| FootageSpec {
                        file: footage.file.clone(),
                        in_sec: from as f64 / 1_000.0,
                        out_sec: to as f64 / 1_000.0,
                        reframe: footage
                            .reframe
                            .iter()
                            .map(|key| crate::document::ReframeSpec {
                                at: to_seconds(key.at),
                                x: f64::from(key.x) / 1_000.0,
                            })
                            .collect(),
                    }),
                }
            })
            .collect();
        // Footage is an addition of format 1.1; a 1.0 file that gains it says so.
        let has_footage = self.front.scenes.iter().any(|s| s.footage.is_some());
        let mut parts = self.front.schema_version.trim().split('.');
        if has_footage && parts.next() == Some("1") && parts.next() == Some("0") {
            self.front.schema_version = "1.1.0".to_string();
        }
    }
}
