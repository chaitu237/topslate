//! `export-timeline`: the cut as OpenTimelineIO or an EDL.

use std::fs;
use std::io::Write;
use std::path::Path;

use topslate_export::{Sources, edl, otio};
use topslate_store::{ProjectStore, SpecStatus};

use crate::output::{Failure, print_json};

/// Writes beside the final name, then renames; never replaces a file that is there.
fn write_new(path: &Path, text: &str) -> Result<(), Failure> {
    if path.exists() {
        return Err(Failure::Usage(format!(
            "{} already exists. Choose another name or remove it first.",
            path.display()
        )));
    }
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
    let partial = path.with_file_name(format!(".{}.partial", name.unwrap_or_default()));
    let write = || -> std::io::Result<()> {
        let mut file = fs::File::create(&partial)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        fs::rename(&partial, path)
    };
    write().map_err(|e| {
        let _ = fs::remove_file(&partial);
        Failure::Failed(format!("Cannot write {}: {e}", path.display()))
    })
}

/// Where the piece for the made scene at `index` goes: beside the timeline file.
fn piece_path(file: &Path, index: usize) -> std::path::PathBuf {
    let stem = file
        .file_stem()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    file.with_file_name(format!("{stem}.scene-{:02}.mp4", index + 1))
}

pub async fn run(
    json: bool,
    dir: &Path,
    otio_file: Option<&Path>,
    edl_file: Option<&Path>,
    piece_preset: Option<&str>,
) -> Result<(), Failure> {
    if otio_file.is_none() && edl_file.is_none() {
        return Err(Failure::Usage(
            "Say what to write: `--otio FILE`, `--edl FILE`, or both.".to_string(),
        ));
    }
    for file in otio_file.into_iter().chain(edl_file) {
        if file.exists() {
            return Err(Failure::Usage(format!(
                "{} already exists. Choose another name or remove it first.",
                file.display()
            )));
        }
    }
    let (project, files) = {
        let mut store = ProjectStore::open(dir).map_err(|e| {
            Failure::Usage(format!("`{}` is not a project folder: {e}", dir.display()))
        })?;
        // A hand edit of the spec file is part of the cut, so it is taken in first.
        match store
            .spec_status()
            .map_err(|e| Failure::Failed(e.to_string()))?
        {
            SpecStatus::ChangedOnDisk => {
                store.apply_spec_from_disk().map_err(|e| {
                    Failure::Usage(format!("The spec file in the project cannot be used: {e}"))
                })?;
            }
            SpecStatus::InvalidOnDisk(reason) => {
                return Err(Failure::Usage(format!(
                    "The spec file in the project cannot be used: {reason}"
                )));
            }
            SpecStatus::InSync | SpecStatus::Missing => {}
        }
        let project = store.project().clone();
        let files: std::collections::HashMap<_, _> = project
            .sequence
            .scenes
            .iter()
            .filter_map(|s| s.footage.as_ref())
            // Whole paths: a relative one would only be right beside the folder it was written from.
            .filter_map(|f| {
                Some((
                    f.asset.clone(),
                    fs::canonicalize(store.asset_path(&f.asset)?).ok()?,
                ))
            })
            .collect();
        (project, files)
    };
    // Both texts are made before either file is written, and the EDL's refusal comes before any
    // piece is rendered, so a refusal leaves nothing behind.
    let edl_text = match edl_file {
        Some(_) => Some(edl(&project).map_err(|e| Failure::Usage(e.to_string()))?),
        None => None,
    };
    if let Some(file) = otio_file {
        let missing: Vec<usize> = (0..project.sequence.scenes.len())
            .filter(|&i| project.sequence.scenes[i].footage.is_none())
            .filter(|&i| !piece_path(file, i).is_file())
            .collect();
        if !missing.is_empty() {
            let preset = piece_preset.map_or_else(
                || match project.aspect {
                    topslate_core::Aspect::Landscape => "landscape-1080".to_string(),
                    topslate_core::Aspect::Vertical => "vertical-1080".to_string(),
                },
                str::to_string,
            );
            let engine = super::offline_engine(dir)?;
            let cancel = super::interrupt_on_ctrl_c(&engine);
            for index in missing {
                if !json {
                    eprintln!("Rendering scene {} for the timeline …", index + 1);
                }
                engine
                    .render_scene_piece(index, &preset, &piece_path(file, index), &cancel)
                    .await
                    .map_err(|e| {
                        if cancel.is_cancelled() {
                            Failure::Interrupted
                        } else {
                            e.into()
                        }
                    })?;
            }
        }
    }
    let otio_text = match otio_file {
        Some(file) => Some(
            otio(
                &project,
                &Sources {
                    footage: &|hash| files.get(hash).cloned(),
                    piece: &|index| Some(piece_path(file, index)).filter(|p| p.is_file()),
                },
            )
            .map_err(|e| Failure::Usage(e.to_string()))?,
        ),
        None => None,
    };
    let mut written = Vec::new();
    if let (Some(file), Some(text)) = (otio_file, &otio_text) {
        write_new(file, text)?;
        written.push(file.display().to_string());
    }
    if let (Some(file), Some(text)) = (edl_file, &edl_text) {
        write_new(file, text)?;
        written.push(file.display().to_string());
    }
    if json {
        print_json(&serde_json::json!({ "written": written }));
    } else {
        for file in &written {
            println!("Wrote {file}");
        }
    }
    Ok(())
}
