//! The spec document: YAML front matter followed by a Markdown body.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

/// A parsed, validated spec file.
#[derive(Clone, Debug, PartialEq)]
pub struct VideoSpec {
    pub front: Frontmatter,
    /// The Markdown after the front matter, trimmed. Preserved exactly on rewrite.
    pub body: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Frontmatter {
    pub rfc_id: String,
    pub schema_version: String,
    pub project_id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub topic: Option<String>,
    pub recipe_ref: String,
    pub creator_thesis: String,
    pub schedule: Schedule,
    pub human_approval: Approval,
    pub render: Render,
    pub target_platforms: Vec<String>,
    pub scenes: Vec<SceneSpec>,
    /// Keys this version does not know. Kept so a rewrite does not drop them.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Schedule {
    pub cron: String,
    pub timezone: String,
    #[serde(default = "one")]
    pub max_concurrent_runs: u8,
}

fn one() -> u8 {
    1
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalStatus {
    Pending,
    Approved,
    Rejected,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Approval {
    pub require_human_signoff: bool,
    pub status: ApprovalStatus,
    pub reviewer: Option<String>,
    pub approved_at: Option<String>,
    /// The script digest that was approved. Approval counts only while this
    /// still equals the current script digest.
    pub approved_spec_sha256: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Render {
    pub fps: u32,
    pub primary_aspect_ratio: String,
    pub secondary_aspect_ratio: Option<String>,
    pub target_lufs: i8,
    pub c2pa_manifest_v2_4: bool,
    pub contains_synthetic_media: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SceneSpec {
    pub id: String,
    pub title: String,
    /// The one place a floating-point time is allowed: the file is written by
    /// people. It is converted to exact time at the project boundary.
    pub duration_sec: f64,
    pub camera_rig: String,
    pub opuscar_style: String,
    pub narration: String,
    pub data_callout: Option<String>,
    /// When given, the scene is a clip of one of the creator's own imported
    /// videos (format 1.1). Its picture and sound replace a made picture and voice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub footage: Option<FootageSpec>,
}

/// A clip of an imported video: which file, and where the clip starts and ends in it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FootageSpec {
    /// The video's name as `topslate assets` lists it.
    pub file: String,
    /// Seconds into the file where the clip starts.
    #[serde(rename = "in")]
    pub in_sec: f64,
    /// Seconds into the file where the clip ends.
    #[serde(rename = "out")]
    pub out_sec: f64,
    /// Where the 9:16 window is pinned across a wider picture. Empty: it follows the subject.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reframe: Vec<ReframeSpec>,
}

/// One pin of the 9:16 window: at `at` seconds into the clip its centre is at `x`, from 0 (the
/// left edge of the picture) to 1 (the right edge). Between two pins it moves in a straight line.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReframeSpec {
    pub at: f64,
    pub x: f64,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SpecError {
    #[error("the spec must start with front matter between two `---` lines")]
    MissingFrontmatter,
    #[error("the front matter is not valid: {0}")]
    InvalidYaml(String),
    #[error("the video needs a title")]
    MissingTitle,
    #[error("the creator thesis must be at least 15 characters")]
    ThesisTooShort,
    #[error("the spec must name at least one target platform")]
    NoPlatforms,
    #[error("the spec must have at least one scene")]
    NoScenes,
    #[error("two scenes share the id `{0}`")]
    DuplicateSceneId(String),
    #[error("scene `{0}` must last between 1.2 and 600 seconds")]
    BadDuration(String),
    #[error("the footage of scene `{scene}` cannot be used: {reason}")]
    BadFootage { scene: String, reason: String },
    #[error("{0} frames per second is not supported; use 24, 25, 30, 48, 50 or 60")]
    UnsupportedFps(u32),
    #[error("the schedule `{0}` is not a 5- or 6-field cron expression")]
    BadCron(String),
    #[error(
        "this file is in format version {0}, which is newer than this program understands; update the program to open it"
    )]
    NewerFormat(String),
}

/// The newest format this program reads. A new major version means files an older program would
/// misread; a minor or patch version only adds things, which are kept and ignored.
pub const SUPPORTED_MAJOR: u32 = 1;

const SUPPORTED_FPS: [u32; 6] = [24, 25, 30, 48, 50, 60];

impl VideoSpec {
    /// A new spec from a brief: the topic and the argument the video makes.
    /// It holds one empty placeholder scene, because a project always has at
    /// least one; research replaces it with a proposed script.
    pub fn from_brief(
        title: &str,
        topic: &str,
        thesis: &str,
        project_id: &str,
    ) -> Result<VideoSpec, SpecError> {
        if title.trim().is_empty() {
            return Err(SpecError::MissingTitle);
        }
        let spec = VideoSpec {
            front: Frontmatter {
                rfc_id: "DRAFT".to_string(),
                schema_version: "1.0.0".to_string(),
                project_id: project_id.to_string(),
                title: title.trim().to_string(),
                topic: Some(topic.trim().to_string()).filter(|t| !t.is_empty()),
                recipe_ref: "default".to_string(),
                creator_thesis: thesis.trim().to_string(),
                schedule: Schedule {
                    cron: "0 14 * * 1".to_string(),
                    timezone: "UTC".to_string(),
                    max_concurrent_runs: 1,
                },
                human_approval: Approval {
                    require_human_signoff: true,
                    status: ApprovalStatus::Pending,
                    reviewer: None,
                    approved_at: None,
                    approved_spec_sha256: None,
                },
                render: Render {
                    fps: 24,
                    primary_aspect_ratio: "16:9".to_string(),
                    secondary_aspect_ratio: Some("9:16".to_string()),
                    target_lufs: -14,
                    c2pa_manifest_v2_4: false,
                    contains_synthetic_media: true,
                },
                target_platforms: vec!["youtube".to_string()],
                scenes: vec![SceneSpec {
                    id: "scene_01".to_string(),
                    title: "Untitled scene".to_string(),
                    duration_sec: 6.0,
                    camera_rig: "default".to_string(),
                    opuscar_style: "documentary_evidence".to_string(),
                    narration: String::new(),
                    data_callout: None,
                    footage: None,
                }],
                extra: BTreeMap::new(),
            },
            body: String::new(),
        };
        spec.validate()?;
        Ok(spec)
    }

    /// Parses and validates the text of a spec file.
    pub fn parse(raw: &str) -> Result<VideoSpec, SpecError> {
        let normalized = raw.replace("\r\n", "\n");
        let text = normalized.trim_start();
        let after_open = text
            .strip_prefix("---\n")
            .ok_or(SpecError::MissingFrontmatter)?;
        let (yaml, body) = match after_open.find("\n---\n") {
            Some(close) => (&after_open[..close], &after_open[close + 5..]),
            None => match after_open.strip_suffix("\n---") {
                Some(yaml) => (yaml, ""),
                None => return Err(SpecError::MissingFrontmatter),
            },
        };
        let front: Frontmatter =
            serde_saphyr::from_str(yaml).map_err(|e| SpecError::InvalidYaml(e.to_string()))?;
        let spec = VideoSpec {
            front,
            body: body.trim().to_string(),
        };
        spec.validate()?;
        Ok(spec)
    }

    /// The file's text: front matter, a blank line, then the body.
    pub fn to_markdown(&self) -> String {
        let yaml = serde_saphyr::to_string(&self.front)
            .expect("front matter holds only strings, numbers, booleans and lists");
        format!("---\n{yaml}---\n\n{}\n", self.body)
    }

    fn validate(&self) -> Result<(), SpecError> {
        let front = &self.front;
        // Only a clearly newer major version is refused: anything older, or not a version at
        // all, opens, because a file that opened once must always open.
        let major = front
            .schema_version
            .trim()
            .split('.')
            .next()
            .and_then(|m| m.parse::<u32>().ok());
        if major.is_some_and(|m| m > SUPPORTED_MAJOR) {
            return Err(SpecError::NewerFormat(
                front.schema_version.trim().to_string(),
            ));
        }
        if front.creator_thesis.trim().chars().count() < 15 {
            return Err(SpecError::ThesisTooShort);
        }
        if front.target_platforms.is_empty() {
            return Err(SpecError::NoPlatforms);
        }
        if front.scenes.is_empty() {
            return Err(SpecError::NoScenes);
        }
        let mut seen = HashSet::new();
        for scene in &front.scenes {
            if !seen.insert(scene.id.as_str()) {
                return Err(SpecError::DuplicateSceneId(scene.id.clone()));
            }
            if !(scene.duration_sec.is_finite() && (1.2..=600.0).contains(&scene.duration_sec)) {
                return Err(SpecError::BadDuration(scene.id.clone()));
            }
            if let Some(footage) = &scene.footage {
                check_footage(scene, footage).map_err(|reason| SpecError::BadFootage {
                    scene: scene.id.clone(),
                    reason,
                })?;
            }
        }
        if !SUPPORTED_FPS.contains(&front.render.fps) {
            return Err(SpecError::UnsupportedFps(front.render.fps));
        }
        if !matches!(front.schedule.cron.split_whitespace().count(), 5 | 6) {
            return Err(SpecError::BadCron(front.schedule.cron.clone()));
        }
        Ok(())
    }
}

/// What can be said about a clip from the file alone; whether the video exists
/// and is long enough is checked against the project.
fn check_footage(scene: &SceneSpec, footage: &FootageSpec) -> Result<(), String> {
    let (start, end) = (footage.in_sec, footage.out_sec);
    if footage.file.trim().is_empty() {
        return Err("it names no file".to_string());
    }
    if !(start.is_finite() && end.is_finite()) || start < 0.0 {
        return Err(
            "the in and out points must be seconds from the start of the file, not negative"
                .to_string(),
        );
    }
    if start >= end {
        return Err(format!(
            "the in point ({start} s) must come before the out point ({end} s)"
        ));
    }
    let length = end - start;
    if !(1.2..=600.0).contains(&length) {
        return Err(format!(
            "the clip is {length:.1} s long; a scene lasts between 1.2 and 600 seconds"
        ));
    }
    if (scene.duration_sec - length).abs() > 0.0005 {
        return Err(format!(
            "duration_sec is {} but the clip from in to out is {length:.3} s; make them equal",
            scene.duration_sec
        ));
    }
    let mut last = f64::NEG_INFINITY;
    for pin in &footage.reframe {
        if !pin.at.is_finite() || pin.at < 0.0 || pin.at <= last {
            return Err(
                "the `reframe` pins must be in order, each at a later time, none before 0"
                    .to_string(),
            );
        }
        if !(0.0..=1.0).contains(&pin.x) {
            return Err(format!(
                "a `reframe` pin has x {}; x goes from 0 (the left edge) to 1 (the right edge)",
                pin.x
            ));
        }
        last = pin.at;
    }
    Ok(())
}
