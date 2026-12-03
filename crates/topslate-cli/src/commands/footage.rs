//! `import` and `assets`: the creator's own video files.

use std::path::Path;

use topslate_media::{Ffmpeg, Probe};
use topslate_pipeline::{Listed, PipelineError, free_disk_bytes, import_footage, list_footage};
use topslate_store::{ProjectStore, StoreError};

use crate::output::{Failure, print_json, seconds};

fn open(dir: &Path) -> Result<ProjectStore, Failure> {
    ProjectStore::open(dir).map_err(|e| match e {
        StoreError::NotAProject(path) => {
            Failure::Usage(format!("`{}` is not a project folder.", path.display()))
        }
        other => Failure::Failed(other.to_string()),
    })
}

fn helper() -> Result<Ffmpeg, Failure> {
    Ffmpeg::locate().map_err(|e| Failure::Failed(e.to_string()))
}

/// One line about a video: size as shown, rate, length, sound tracks.
fn describe(probe: &Probe) -> String {
    let mut parts = vec![probe.codec.clone()];
    if let Some((w, h)) = probe.display_size() {
        parts.push(format!("{w}×{h}"));
    }
    if let Some(video) = &probe.video {
        let (num, den) = video.frame_rate;
        let rate = if den == 1 {
            format!("{num}")
        } else {
            format!("{:.2}", f64::from(num) / f64::from(den))
        };
        parts.push(format!(
            "{rate} frames a second{}",
            if video.variable_rate { ", uneven" } else { "" }
        ));
        if video.rotation != 0 {
            parts.push(format!("turned {}°", video.rotation));
        }
        parts.push(match video.audio_tracks {
            0 => "no sound".to_string(),
            1 => "1 sound track".to_string(),
            n => format!("{n} sound tracks"),
        });
    }
    if let Some(length) = probe.duration {
        parts.push(seconds(length));
    }
    parts.join(", ")
}

fn probe_json(probe: &Probe) -> serde_json::Value {
    let mut value = serde_json::to_value(probe).unwrap_or_default();
    if let Some((w, h)) = probe.display_size() {
        value["display_width"] = w.into();
        value["display_height"] = h.into();
    }
    if let Some(length) = probe.duration {
        value["seconds"] = (length.to_millis() as f64 / 1000.0).into();
    }
    value
}

pub fn import(json: bool, dir: &Path, files: &[std::path::PathBuf]) -> Result<(), Failure> {
    let mut store = open(dir)?;
    let ffmpeg = helper()?;
    let mut done = Vec::new();
    let mut refused = Vec::new();
    for file in files {
        if !json {
            eprintln!("Checking {} …", file.display());
        }
        match import_footage(&mut store, &ffmpeg, file, &free_disk_bytes) {
            Ok(imported) => {
                if !json {
                    println!(
                        "Imported {}: {}{}",
                        file.display(),
                        describe(&imported.probe),
                        if imported.proxy.is_some() {
                            "; a proxy was made for previews"
                        } else {
                            ""
                        }
                    );
                }
                done.push(serde_json::json!({
                    "file": file.display().to_string(),
                    "asset": imported.asset.as_str(),
                    "probe": probe_json(&imported.probe),
                    "proxy": imported.proxy.map(|p| p.display().to_string()),
                }));
            }
            Err(PipelineError::Refused(message)) => {
                if !json {
                    eprintln!("{message}");
                }
                refused.push(serde_json::json!({
                    "file": file.display().to_string(),
                    "reason": message,
                }));
            }
            Err(e) => return Err(Failure::Failed(e.to_string())),
        }
    }
    let total = refused.len();
    let answer = serde_json::json!({ "imported": done, "refused": refused });
    if total == 0 {
        if json {
            print_json(&answer);
        }
        Ok(())
    } else {
        Err(Failure::Partly {
            message: format!("{total} of {} files were not imported.", files.len()),
            done: answer,
        })
    }
}

pub fn assets(json: bool, dir: &Path) -> Result<(), Failure> {
    let store = open(dir)?;
    let listed: Vec<Listed> = list_footage(&store).map_err(|e| Failure::Failed(e.to_string()))?;
    if json {
        print_json(&serde_json::json!({
            "videos": listed.iter().map(|l| serde_json::json!({
                "asset": l.asset.as_str(),
                "name": l.name,
                "bytes": l.bytes,
                "probe": l.probe.as_ref().map(probe_json),
                "proxy": l.proxy.as_ref().map(|p| p.display().to_string()),
            })).collect::<Vec<_>>()
        }));
        return Ok(());
    }
    if listed.is_empty() {
        println!(
            "No videos imported yet. Add one with: topslate import {} FILE",
            dir.display()
        );
        return Ok(());
    }
    for item in &listed {
        println!(
            "{}  {}  {:.1} MB{}{}",
            &item.asset.as_str()[..12],
            item.name,
            item.bytes as f64 / 1_000_000.0,
            item.probe
                .as_ref()
                .map(|p| format!("  {}", describe(p)))
                .unwrap_or_default(),
            if item.proxy.is_some() {
                "  (proxy)"
            } else {
                ""
            }
        );
    }
    Ok(())
}
