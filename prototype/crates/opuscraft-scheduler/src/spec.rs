//! `video.spec.md` RFC parser, validator, and cryptographic digest lock.
//!
//! `video.spec.md` is the canonical single source of truth for every autonomous
//! OpusCraft Studio production run. If the file changes on disk, its SHA-256
//! digest changes and the Treadle scheduler invalidates stale downstream stages.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SpecError {
    #[error("failed to read video.spec.md from disk: {0}")]
    Io(#[from] std::io::Error),

    #[error("video.spec.md must begin with YAML frontmatter delimited by `---`")]
    MissingFrontmatter,

    #[error("invalid YAML frontmatter in video.spec.md: {0}")]
    InvalidYaml(#[from] serde_yaml::Error),

    #[error("invalid cron expression `{expr}`: {reason}")]
    InvalidCron { expr: String, reason: String },

    #[error("creator_thesis must be at least 15 characters for monetization originality compliance")]
    ThesisTooShort,

    #[error("video.spec.md must declare at least one target platform")]
    EmptyPlatforms,

    #[error("video.spec.md must define at least one Q-Map scene beat")]
    EmptySceneBeats,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpecApprovalStatus {
    Pending,
    Approved,
    Rejected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetPlatform {
    Youtube,
    InstagramReels,
    XVideo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SchedulePolicy {
    /// Standard 5- or 6-field cron schedule (e.g. "0 0 14 * * *" or "0 14 * * 1,4").
    pub cron: String,
    pub timezone: String,
    #[serde(default = "default_max_concurrent")]
    pub max_concurrent_runs: u8,
}

fn default_max_concurrent() -> u8 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApprovalGatePolicy {
    pub require_human_signoff: bool,
    pub status: SpecApprovalStatus,
    pub reviewer: Option<String>,
    pub approved_at: Option<DateTime<Utc>>,
    /// Optional digest pinned at approval time; must match current spec digest.
    pub approved_spec_sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenderSpecPolicy {
    /// Master frame rate dividing 705,600,000 Flicks/sec evenly (24, 30, or 60).
    pub fps: u32,
    pub primary_aspect_ratio: String,
    pub secondary_aspect_ratio: Option<String>,
    pub target_lufs: i8,
    pub c2pa_manifest_v2_4: bool,
    pub contains_synthetic_media: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SceneBeatSpec {
    pub id: String,
    pub title: String,
    pub duration_sec: f64,
    pub camera_rig: String,
    pub opuscar_style: String,
    pub narration: String,
    pub data_callout: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoSpecFrontmatter {
    pub rfc_id: String,
    pub schema_version: String,
    pub project_id: String,
    pub title: String,
    pub recipe_ref: String,
    pub model_radar_profile: String,
    pub creator_thesis: String,
    pub schedule: SchedulePolicy,
    pub human_approval: ApprovalGatePolicy,
    pub render: RenderSpecPolicy,
    pub target_platforms: Vec<TargetPlatform>,
    pub scenes: Vec<SceneBeatSpec>,
}

/// Immutable parsed representation of `video.spec.md` paired with its canonical content SHA-256 digest.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoSpecDocument {
    pub frontmatter: VideoSpecFrontmatter,
    pub markdown_body: String,
    /// SHA-256 over canonical creative/schedule/render/scene fields + RFC body
    /// (excluding mutable `human_approval` sign-off fields so approving in-place resumes cleanly).
    pub content_sha256: String,
}

impl VideoSpecDocument {
    /// Loads and validates `video.spec.md` directly from a filesystem path.
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, SpecError> {
        let raw = std::fs::read_to_string(path)?;
        Self::parse(&raw)
    }

    /// Parses RFC Markdown with YAML frontmatter and computes its canonical `content_sha256` digest.
    pub fn parse(raw: &str) -> Result<Self, SpecError> {
        let normalized = raw.replace("\r\n", "\n");
        let trimmed = normalized.trim_start();
        if !trimmed.starts_with("---\n") {
            return Err(SpecError::MissingFrontmatter);
        }

        let after_open = &trimmed[4..];
        let close_idx = after_open
            .find("\n---\n")
            .ok_or(SpecError::MissingFrontmatter)?;

        let yaml_slice = &after_open[..close_idx];
        let markdown_body = after_open[close_idx + 5..].trim().to_string();

        let frontmatter: VideoSpecFrontmatter = serde_yaml::from_str(yaml_slice)?;

        let canonical_payload = serde_json::json!({
            "rfc_id": &frontmatter.rfc_id,
            "schema_version": &frontmatter.schema_version,
            "project_id": &frontmatter.project_id,
            "title": &frontmatter.title,
            "recipe_ref": &frontmatter.recipe_ref,
            "model_radar_profile": &frontmatter.model_radar_profile,
            "creator_thesis": &frontmatter.creator_thesis,
            "schedule": &frontmatter.schedule,
            "render": &frontmatter.render,
            "target_platforms": &frontmatter.target_platforms,
            "scenes": &frontmatter.scenes,
            "markdown_body": &markdown_body,
        });

        let mut hasher = Sha256::new();
        hasher.update(canonical_payload.to_string().as_bytes());
        let content_sha256 = format!("{:x}", hasher.finalize());

        let doc = Self {
            frontmatter,
            markdown_body,
            content_sha256,
        };
        doc.validate()?;
        Ok(doc)
    }

    /// Enforces RFC invariants required before the Treadle scheduler accepts a run.
    pub fn validate(&self) -> Result<(), SpecError> {
        if self.frontmatter.creator_thesis.trim().chars().count() < 15 {
            return Err(SpecError::ThesisTooShort);
        }
        if self.frontmatter.target_platforms.is_empty() {
            return Err(SpecError::EmptyPlatforms);
        }
        if self.frontmatter.scenes.is_empty() {
            return Err(SpecError::EmptySceneBeats);
        }

        // Normalize 5-field POSIX cron ("0 14 * * 1,4") to 6-field ("0 0 14 * * 1,4") for `cron` crate
        let fields: Vec<&str> = self.frontmatter.schedule.cron.split_whitespace().collect();
        let cron_6 = match fields.len() {
            5 => format!("0 {}", self.frontmatter.schedule.cron.trim()),
            6 | 7 => self.frontmatter.schedule.cron.trim().to_string(),
            _ => {
                return Err(SpecError::InvalidCron {
                    expr: self.frontmatter.schedule.cron.clone(),
                    reason: "expected 5 or 6 cron fields".to_string(),
                })
            }
        };

        cron_6
            .parse::<cron::Schedule>()
            .map_err(|e| SpecError::InvalidCron {
                expr: self.frontmatter.schedule.cron.clone(),
                reason: e.to_string(),
            })?;

        Ok(())
    }

    /// Returns true only if human sign-off is satisfied AND bound to the current `video.spec.md` content digest.
    pub fn is_human_gate_satisfied(&self) -> bool {
        let gate = &self.frontmatter.human_approval;
        if !gate.require_human_signoff {
            return true;
        }
        if gate.status != SpecApprovalStatus::Approved {
            return false;
        }
        match &gate.approved_spec_sha256 {
            Some(pinned) => pinned == &self.content_sha256,
            None => true,
        }
    }

    /// Total timeline duration in integer Flicks (1 second = 705,600,000 Flicks).
    pub fn total_duration_flicks(&self) -> i64 {
        const FLICKS_PER_SEC: f64 = 705_600_000.0;
        self.frontmatter
            .scenes
            .iter()
            .map(|s| (s.duration_sec * FLICKS_PER_SEC).round() as i64)
            .sum()
    }
}
