//! The Export panel's side of the door (E18): the sizes a project can be written in, writing them,
//! and handing the cut to another editor. Everything goes through the program's own `render` and
//! `export-timeline`, so the panel writes exactly what the command line writes, checked the same way.

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::{Answer, Api, ApiError, Progress, open, progress_of};

/// One size the project can be written in, from `data/presets.toml`.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportChoice {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub vertical: bool,
    /// The same shape as the project (offered first).
    pub own_shape: bool,
    /// The largest file the platform takes, in bytes, when it publishes one.
    pub max_bytes: Option<u64>,
    /// What the platform publishes and what it does not, and when that was read.
    pub source: Option<String>,
}

/// One check of a written video, in the program's own words.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportCheck {
    pub name: String,
    pub detail: String,
    pub passed: bool,
}

/// One size written: the video, its caption files, and how its checks went.
#[derive(Debug, Clone, PartialEq)]
pub struct Exported {
    pub size: String,
    pub video: PathBuf,
    /// The `.srt` and `.vtt` beside it.
    pub captions: Vec<PathBuf>,
    pub bytes: u64,
    pub checks: Vec<ExportCheck>,
    /// Every check passed.
    pub passed: bool,
    /// The picture was copied from the footage instead of drawn again.
    pub copied: bool,
    /// When copying was asked for and could not be done: why, one sentence a reason.
    pub not_copied: Vec<String>,
}

impl Api {
    /// Every size in `data/presets.toml`, once: the project's own shape first, then the other.
    pub fn export_choices(&self, dir: &Path) -> Result<Vec<ExportChoice>, ApiError> {
        let vertical = open(dir)?.project().aspect == topslate_core::Aspect::Vertical;
        let data = topslate_data::load().map_err(|e| ApiError::Store(e.to_string()))?;
        let mut choices: Vec<ExportChoice> = data
            .presets
            .into_iter()
            .map(|p| {
                let tall = p.aspect == topslate_core::Aspect::Vertical;
                ExportChoice {
                    name: p.name,
                    width: p.width,
                    height: p.height,
                    vertical: tall,
                    own_shape: tall == vertical,
                    max_bytes: p.max_bytes,
                    source: p.source,
                }
            })
            .collect();
        // Stable: within each shape the data file's order is kept.
        choices.sort_by_key(|c| !c.own_shape);
        Ok(choices)
    }

    /// Writes the project in each of `sizes` with the program's `render`, drawing every frame
    /// again unless `copy` is asked for and possible. Nothing is spent: only what is made already
    /// is used, and a project with something missing is refused with the program's own sentence.
    pub fn export(
        &self,
        dir: &Path,
        sizes: &[String],
        copy: bool,
        mut progress: impl FnMut(Progress),
    ) -> Result<Vec<Exported>, ApiError> {
        if sizes.is_empty() {
            return Err(ApiError::Store(
                "Choose at least one size to write the video in.".into(),
            ));
        }
        let dir = std::fs::canonicalize(dir)
            .map_err(|e| ApiError::Store(format!("The project could not be found: {e}.")))?;
        let mut args = vec![dir.to_string_lossy().into_owned()];
        for size in sizes {
            args.extend(["--preset".to_string(), size.clone()]);
        }
        if copy {
            args.push("--copy".into());
        }
        let mut made = 0;
        let mut on_line = |line: &str| {
            if let Some(p) = progress_of(line, &mut made) {
                progress(p);
            }
        };
        match self.run_watched("render", &args, None, &mut on_line)? {
            Answer::Done(done) => exported_from(&done, &dir, copy),
            Answer::NeedsYes { message, .. } | Answer::Failed { message, .. } => {
                Err(ApiError::Store(message))
            }
        }
    }

    /// Writes the cut for another editor with the program's `export-timeline`: an OTIO file, an
    /// EDL (footage only), or both. A file that exists already is never replaced.
    pub fn hand_off(
        &self,
        dir: &Path,
        otio: Option<&Path>,
        edl: Option<&Path>,
    ) -> Result<Vec<PathBuf>, ApiError> {
        if otio.is_none() && edl.is_none() {
            return Err(ApiError::Store(
                "Choose an OTIO file, an EDL, or both, to hand the cut over.".into(),
            ));
        }
        let mut args = vec![dir.to_string_lossy().into_owned()];
        if let Some(file) = otio {
            args.extend(["--otio".to_string(), file.to_string_lossy().into_owned()]);
        }
        if let Some(file) = edl {
            args.extend(["--edl".to_string(), file.to_string_lossy().into_owned()]);
        }
        match self.run("export-timeline", &args, None)? {
            Answer::Done(done) => Ok(done["written"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(PathBuf::from)
                .collect()),
            Answer::NeedsYes { message, .. } | Answer::Failed { message, .. } => {
                Err(ApiError::Store(message))
            }
        }
    }
}

/// Reads the program's answer to `render`. A path it gives relative is relative to where the
/// project sits.
fn exported_from(done: &Value, dir: &Path, copy: bool) -> Result<Vec<Exported>, ApiError> {
    let base = dir.parent().unwrap_or(dir);
    let path = |v: &Value| {
        v.as_str().map(|p| {
            let p = Path::new(p);
            if p.is_absolute() {
                p.to_path_buf()
            } else {
                base.join(p)
            }
        })
    };
    let renders = done["renders"]
        .as_array()
        .filter(|r| !r.is_empty())
        .ok_or_else(|| ApiError::Store("The video was not written.".into()))?;
    renders
        .iter()
        .map(|render| {
            let video = path(&render["video"])
                .ok_or_else(|| ApiError::Store("The video was not written.".into()))?;
            let checks: Vec<ExportCheck> = render["checks"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|c| ExportCheck {
                    name: c["name"].as_str().unwrap_or_default().to_string(),
                    detail: c["detail"].as_str().unwrap_or_default().to_string(),
                    passed: c["passed"].as_bool().unwrap_or(false),
                })
                .collect();
            let copied = render["copy"]["copied"].as_bool().unwrap_or(false);
            let not_copied = if copy && !copied {
                render["copy"]["reasons"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            } else {
                Vec::new()
            };
            Ok(Exported {
                size: render["preset"].as_str().unwrap_or_default().to_string(),
                bytes: std::fs::metadata(&video).map(|m| m.len()).unwrap_or(0),
                captions: [path(&render["srt"]), path(&render["vtt"])]
                    .into_iter()
                    .flatten()
                    .collect(),
                passed: !checks.is_empty() && checks.iter().all(|c| c.passed),
                checks,
                video,
                copied,
                not_copied,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failing_check_comes_back_failed_with_its_sentence_and_the_video_is_not_passed() {
        let done = serde_json::json!({"renders": [{
            "preset": "sharechat-vertical",
            "video": "a.topslate/renders/a.sharechat-vertical.mp4",
            "srt": "a.topslate/renders/a.sharechat-vertical.srt",
            "vtt": "a.topslate/renders/a.sharechat-vertical.vtt",
            "copy": null,
            "checks": [
                {"name": "streams", "detail": "video h264, audio aac", "passed": true},
                {"name": "file size", "detail": "61000000 bytes, limit 50000000", "passed": false}
            ]
        }]});
        let written = exported_from(&done, Path::new("/work/a.topslate"), false).unwrap();
        let one = &written[0];
        assert!(!one.passed);
        assert_eq!(
            one.checks[1],
            ExportCheck {
                name: "file size".into(),
                detail: "61000000 bytes, limit 50000000".into(),
                passed: false
            }
        );
        assert_eq!(
            one.video,
            Path::new("/work/a.topslate/renders/a.sharechat-vertical.mp4")
        );
        assert_eq!(one.captions.len(), 2);
    }

    #[test]
    fn an_answer_with_no_checks_is_not_called_passed() {
        let done = serde_json::json!({"renders": [{"preset": "draft-360", "video": "/v.mp4", "checks": []}]});
        assert!(!exported_from(&done, Path::new("/p"), false).unwrap()[0].passed);
    }
}
