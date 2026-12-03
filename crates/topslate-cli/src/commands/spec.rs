//! `topslate spec check`: whether a spec file can be used, and what to look at before it is.

use std::fs;
use std::path::Path;

use topslate_data::Data;
use topslate_render::{Fonts, uncovered_characters};
use topslate_spec::VideoSpec;

use crate::args::SpecAction;
use crate::output::{Failure, print_json};

/// The published description of the front matter (`spec/video.spec.schema.json`), built in.
const SCHEMA: &str = include_str!("../../../../spec/video.spec.schema.json");

pub fn run(json: bool, action: &SpecAction) -> Result<(), Failure> {
    match action {
        SpecAction::Check { file } => check(json, file),
    }
}

/// What the check found. Errors stop a file from being used; warnings are about things that work.
struct Findings {
    errors: Vec<String>,
    warnings: Vec<String>,
    notes: Vec<String>,
}

fn findings(spec: &VideoSpec, data: &Data) -> Findings {
    let mut found = Findings {
        errors: Vec::new(),
        warnings: Vec::new(),
        notes: Vec::new(),
    };
    let fonts = Fonts::bundled();
    for scene in &spec.front.scenes {
        // The same text the render checks, for the same reason: such characters would be missing from the captions.
        let text = format!(
            "{} {}",
            scene.narration,
            scene.data_callout.as_deref().unwrap_or("")
        );
        let missing = uncovered_characters(&text, &fonts);
        if !missing.is_empty() {
            let shown: String = missing.iter().take(12).collect();
            found.errors.push(format!(
                "scene `{}` has characters no bundled font can draw ({shown}{}), so the video would not be made",
                scene.id,
                if missing.len() > 12 { " and more" } else { "" }
            ));
        }
        if scene.narration.trim().is_empty() {
            found.warnings.push(format!(
                "scene `{}` has no narration, so it gets no voice and no captions",
                scene.id
            ));
        }
        if !data.cameras.knows(&scene.camera_rig) {
            found.warnings.push(format!(
                "scene `{}` names the camera move `{}`, which is not in data/cameras.toml, so the default move is used",
                scene.id, scene.camera_rig
            ));
        }
    }
    let ratios = [
        Some(spec.front.render.primary_aspect_ratio.as_str()),
        spec.front.render.secondary_aspect_ratio.as_deref(),
    ];
    for ratio in ratios.into_iter().flatten() {
        if ratio != "16:9" && ratio != "9:16" {
            found.warnings.push(format!(
                "the aspect ratio `{ratio}` is not one this program makes; it is treated as 16:9"
            ));
        }
    }
    // The published format, for anything else that does not match it. The program opened the file,
    // so this is advice, not a reason to refuse.
    if let (Ok(schema), Ok(value)) = (
        serde_json::from_str::<serde_json::Value>(SCHEMA),
        serde_json::to_value(&spec.front),
    ) && let Err(why) = topslate_providers::schema::check(&value, &schema)
        && !why.contains("aspect_ratio")
    {
        found.warnings.push(format!(
            "the published format (spec/SPEC.md) does not allow this: {why}"
        ));
    }
    let known: Vec<String> = serde_json::from_str::<serde_json::Value>(SCHEMA)
        .ok()
        .and_then(|s| {
            s["properties"]
                .as_object()
                .map(|p| p.keys().cloned().collect())
        })
        .unwrap_or_default();
    for key in spec.front.extra.keys() {
        if !known.contains(key) {
            found.notes.push(format!(
                "the key `{key}` is not part of the format; it is kept when the file is rewritten and otherwise ignored"
            ));
        }
    }
    found
}

fn check(json: bool, file: &Path) -> Result<(), Failure> {
    let text = fs::read_to_string(file)
        .map_err(|e| Failure::Usage(format!("Cannot read {}: {e}", file.display())))?;
    let spec =
        VideoSpec::parse(&text).map_err(|e| Failure::Usage(format!("{}: {e}", file.display())))?;
    let data = super::data()?;
    let found = findings(&spec, &data);
    if !found.errors.is_empty() {
        return Err(Failure::Usage(format!(
            "{}: {}",
            file.display(),
            found.errors.join("; ")
        )));
    }
    let seconds: f64 = spec.front.scenes.iter().map(|s| s.duration_sec).sum();
    if json {
        print_json(&serde_json::json!({
            "file": file.display().to_string(),
            "valid": true,
            "schema_version": spec.front.schema_version,
            "title": spec.front.title,
            "scenes": spec.front.scenes.len(),
            "seconds": seconds,
            "approved": spec.is_approved(),
            "warnings": found.warnings,
            "notes": found.notes,
        }));
        return Ok(());
    }
    println!(
        "{}: ok. \"{}\", {} scene{}, about {seconds:.1} seconds, format {}.",
        file.display(),
        spec.front.title,
        spec.front.scenes.len(),
        if spec.front.scenes.len() == 1 {
            ""
        } else {
            "s"
        },
        spec.front.schema_version,
    );
    println!(
        "{}",
        if spec.is_approved() {
            "The script is approved."
        } else {
            "The script is not approved yet."
        }
    );
    for warning in &found.warnings {
        println!("warning: {warning}");
    }
    for note in &found.notes {
        println!("note: {note}");
    }
    Ok(())
}
