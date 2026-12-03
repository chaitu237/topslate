//! `new`, `status` and `estimate`.

use std::fs;
use std::path::Path;

use topslate_jobs::Caps;
use topslate_spec::VideoSpec;
use topslate_store::{ProjectStore, StoreError};

use super::{engine_with, offline_engine, options};
use crate::args::{Make, Provider};
use crate::output::{Failure, print_json, seconds};

pub(super) fn read_spec(path: &Path) -> Result<VideoSpec, Failure> {
    let text = fs::read_to_string(path)
        .map_err(|e| Failure::Usage(format!("Cannot read {}: {e}", path.display())))?;
    VideoSpec::parse(&text).map_err(|e| Failure::Usage(format!("{}: {e}", path.display())))
}

pub(super) fn create(dir: &Path, spec: &VideoSpec) -> Result<(), Failure> {
    match ProjectStore::create(dir, spec) {
        Ok(store) => {
            drop(store);
            Ok(())
        }
        Err(StoreError::AlreadyExists(path)) => Err(Failure::Failed(format!(
            "`{}` already exists; nothing was changed.",
            path.display()
        ))),
        Err(e) => Err(Failure::Failed(e.to_string())),
    }
}

pub fn new(
    json: bool,
    dir: &Path,
    spec: Option<&Path>,
    title: Option<&str>,
    topic: Option<&str>,
    thesis: Option<&str>,
    shape: Option<&str>,
) -> Result<(), Failure> {
    if spec.is_some() && shape.is_some() {
        return Err(Failure::Usage(
            "--shape goes with a brief; a spec file says its own shape.".to_string(),
        ));
    }
    let mut spec = match (spec, title, thesis) {
        (Some(file), None, None) if topic.is_none() => read_spec(file)?,
        (Some(_), ..) => {
            return Err(Failure::Usage(
                "Give either --spec, or --title and --thesis, not both.".to_string(),
            ));
        }
        (None, Some(title), Some(thesis)) => {
            let id = format!("proj_{}", ulid::Ulid::generate().to_string().to_lowercase());
            VideoSpec::from_brief(title, topic.unwrap_or(title), thesis, &id)
                .map_err(|e| Failure::Usage(format!("The brief is not enough yet: {e}.")))?
        }
        (None, ..) => {
            return Err(Failure::Usage(
                "Give --spec <file>, or a brief: --title <title> --thesis <the argument the video makes> (and optionally --topic)."
                    .to_string(),
            ));
        }
    };
    match shape {
        None | Some("16:9") => {}
        Some("9:16") => {
            spec.front.render.primary_aspect_ratio = "9:16".to_string();
            spec.front.render.secondary_aspect_ratio = Some("16:9".to_string());
        }
        Some(other) => {
            return Err(Failure::Usage(format!(
                "`{other}` is not a shape. Give 16:9 or 9:16."
            )));
        }
    }
    create(dir, &spec)?;
    if json {
        print_json(&serde_json::json!({ "project": dir }));
    } else {
        println!("Created {}", dir.display());
    }
    Ok(())
}

pub fn draft(json: bool, dir: &Path) -> Result<(), Failure> {
    let report = offline_engine(dir)?.draft()?;
    if json {
        print_json(&serde_json::json!({ "draft": report }));
    } else {
        println!(
            "Wrote a placeholder script of {} scenes from the brief's own words. Spent nothing.",
            report.scenes_written
        );
        println!("The script is in {}.", dir.join("video.spec.md").display());
    }
    Ok(())
}

pub fn status(json: bool, dir: &Path) -> Result<(), Failure> {
    let status = offline_engine(dir)?.status()?;
    if json {
        print_json(&serde_json::to_value(&status).unwrap_or_default());
        return Ok(());
    }
    println!(
        "{} — {} scenes, {}",
        status.title,
        status.scenes,
        seconds(status.duration)
    );
    println!("spent: {}", status.spent);
    if status.problems.is_empty() {
        println!("problems: none");
    } else {
        println!("problems:");
        for problem in &status.problems {
            println!("  - {}", problem.message);
        }
    }
    if !status.uncovered_characters.is_empty() {
        let shown: String = status.uncovered_characters.iter().collect();
        println!("characters no bundled font can draw (left out of captions): {shown}");
    }
    if status.renders.is_empty() {
        println!("renders: none yet");
    } else {
        println!("renders:");
        for render in &status.renders {
            println!("  {}", render.display());
        }
    }
    Ok(())
}

/// The price of a run. The estimate stays free and offline unless `--if-unavailable` is given:
/// then, with a stored key, the provider's model list (a free call) is read and the estimate is of
/// the run as that policy would make it, with what would be replaced said first.
pub async fn estimate(
    json: bool,
    dir: &Path,
    provider: &Provider,
    make: &Make,
) -> Result<(), Failure> {
    let (chosen, substitutions) = if provider.if_unavailable.is_some() {
        super::models::check(provider, make.pictures.is_some()).await?
    } else {
        (provider.clone(), Vec::new())
    };
    let provider = &chosen;
    let engine = engine_with(dir, provider, Caps::default(), Some(make))?;
    let report = engine.estimate(&options(make, &engine, provider)?)?;
    if json {
        let mut value = serde_json::to_value(&report).unwrap_or_default();
        if !substitutions.is_empty() {
            value["substitutions"] = substitutions
                .iter()
                .map(|s| serde_json::json!({"asked": s.asked, "used": s.used}))
                .collect();
        }
        print_json(&value);
        return Ok(());
    }
    for substitution in &substitutions {
        println!("{}", super::models::describe(substitution));
    }
    if report.lines.is_empty() {
        println!("Nothing left to make: spending would be {}.", report.total);
    } else {
        for line in &report.lines {
            println!("{} × {} = {}", line.count, line.kind.as_str(), line.cost);
        }
        println!("total: about {}", report.total);
    }
    Ok(())
}
