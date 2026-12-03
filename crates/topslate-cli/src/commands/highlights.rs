//! `highlights` and `clips`: the best moments of a talk, each as its own project.

use std::fs;
use std::path::{Path, PathBuf};

use topslate_core::highlights::{Moment, Spoken, evenly_spaced};
use topslate_core::transcript::HeardWord;
use topslate_core::{Flicks, Micros};
use topslate_jobs::Caps;
use topslate_media::Ffmpeg;
use topslate_spec::VideoSpec;
use topslate_store::{ProjectStore, TranscriptSource};

use super::words::{open, words_of};
use super::{engine, interrupt_on_ctrl_c, require_approval, watch};
use crate::args::{Provider, Spend};
use crate::output::{Failure, dollars_up, print_json};

const FILE: &str = "highlights.json";

pub async fn highlights(
    json: bool,
    dir: &Path,
    count: u32,
    seconds: &str,
    provider: &Provider,
    spend: &Spend,
) -> Result<(), Failure> {
    let (min, max) = parse_range(seconds)?;
    let store = open(dir)?;
    let heard = words_of(&store, dir)?;
    let spoken: Vec<Spoken> = heard
        .iter()
        .map(|word| Spoken {
            text: word.word.clone(),
            start: word.source_start,
            end: word.source_end,
        })
        .collect();
    let (moments, spent) = if provider.stand_in.is_some() {
        let moments = evenly_spaced(&spoken, count as usize, min, max).map_err(Failure::Failed)?;
        (moments, Micros::ZERO)
    } else {
        if provider.offline && provider.text_provider.is_none() {
            return Err(Failure::Usage(
                "With --offline, highlights need a text model on this computer: add --text-provider local, or --stand-in for evenly spaced moments.".into(),
            ));
        }
        let engine = engine(
            dir,
            provider,
            Caps {
                project: spend.project_cap,
                day: spend.day_cap,
            },
        )?;
        watch(&engine);
        let cancel = interrupt_on_ctrl_c(&engine);
        let total = engine.highlight_estimate(count as usize, min, max)?;
        let estimate = topslate_pipeline::EstimateReport {
            lines: if total > Micros::ZERO {
                vec![topslate_pipeline::EstimateLine {
                    kind: topslate_jobs::JobKind::Highlights,
                    count: 1,
                    cost: total,
                }]
            } else {
                Vec::new()
            },
            total,
            seconds: 0,
        };
        require_approval(
            &estimate,
            spend.approve,
            &format!(
                "topslate highlights {} --count {count} --seconds {seconds}",
                dir.display()
            ),
        )?;
        let report = engine
            .highlights(count as usize, min, max)
            .await
            .map_err(|e| {
                if cancel.is_cancelled() {
                    Failure::Interrupted
                } else {
                    e.into()
                }
            })?;
        (report.moments, report.spent)
    };
    save(dir, &moments)?;
    if json {
        print_json(&serde_json::json!({
            "spent": spent.0,
            "highlights": moments,
        }));
    } else {
        println!(
            "{} highlights, spent {}. Make a project for each with: topslate clips {}",
            moments.len(),
            dollars_up(spent),
            dir.display()
        );
        for (index, moment) in moments.iter().enumerate() {
            println!(
                "  {}. {} (words {}–{})",
                index + 1,
                moment.title,
                moment.first,
                moment.last
            );
            if let Some(note) = &moment.note {
                println!("     note: {note}");
            }
        }
    }
    Ok(())
}

pub fn clips(json: bool, dir: &Path) -> Result<(), Failure> {
    let store = open(dir)?;
    let moments = load(dir)?;
    let heard = words_of(&store, dir)?;
    let ffmpeg = Ffmpeg::locate().map_err(|e| Failure::Failed(e.to_string()))?;
    let root = clip_root(dir);
    if root.exists() {
        return Err(Failure::Failed(format!(
            "`{}` already exists; nothing was changed.",
            root.display()
        )));
    }
    fs::create_dir(&root).map_err(|e| Failure::Failed(e.to_string()))?;
    let mut projects = Vec::new();
    for (index, moment) in moments.iter().enumerate() {
        if moment.first < 1 || moment.last > heard.len() || moment.first > moment.last {
            let _ = fs::remove_dir_all(&root);
            return Err(Failure::Failed(format!(
                "highlight {} names words that are not in the transcript, so no projects were made",
                index + 1
            )));
        }
        let slice = &heard[moment.first - 1..moment.last];
        let scene = slice[0].scene.clone();
        if slice.iter().any(|word| word.scene != scene) {
            let _ = fs::remove_dir_all(&root);
            return Err(Failure::Failed(format!(
                "highlight {} uses words from more than one clip, so no projects were made",
                index + 1
            )));
        }
        let footage = store
            .project()
            .sequence
            .scenes
            .iter()
            .find(|item| item.id == scene)
            .and_then(|item| item.footage.clone())
            .ok_or_else(|| {
                Failure::Failed("the clip's video is no longer in the project".into())
            })?;
        let source = store.asset_path(&footage.asset).ok_or_else(|| {
            Failure::Failed(format!(
                "the video `{}` is missing from the project",
                footage.file
            ))
        })?;
        let cues = store
            .transcript(&footage.asset)
            .map_err(|e| Failure::Failed(e.to_string()))?
            .map(|(cues, _)| cues)
            .unwrap_or_default();
        let clip_dir = root.join(format!("{:02}.topslate", index + 1));
        let made = make_clip(&clip_dir, moment, slice, &footage, &source, &cues, &ffmpeg);
        if let Err(error) = made {
            let _ = fs::remove_dir_all(&root);
            return Err(error);
        }
        projects.push(clip_dir);
    }
    if json {
        print_json(&serde_json::json!({
            "projects": projects.iter().map(|path| path.display().to_string()).collect::<Vec<_>>(),
        }));
    } else {
        println!("{} projects:", projects.len());
        for path in &projects {
            println!("  {}", path.display());
        }
    }
    Ok(())
}

fn make_clip(
    dir: &Path,
    moment: &Moment,
    slice: &[HeardWord],
    footage: &topslate_core::Footage,
    source: &Path,
    cues: &[topslate_core::WordCue],
    ffmpeg: &Ffmpeg,
) -> Result<(), Failure> {
    let in_sec = slice[0].source_start.to_millis() as f64 / 1_000.0;
    let out_sec = slice.last().unwrap().source_end.to_millis() as f64 / 1_000.0;
    let id = format!("proj_{}", ulid::Ulid::generate().to_string().to_lowercase());
    let thesis = if moment.reason.chars().count() >= 15 {
        moment.reason.clone()
    } else {
        format!("{} This is one moment from the longer talk.", moment.reason)
    };
    let mut spec = VideoSpec::from_brief(&moment.title, "highlight", &thesis, &id)
        .map_err(|e| Failure::Failed(e.to_string()))?;
    spec.front.schema_version = "1.1.0".to_string();
    spec.front.render.primary_aspect_ratio = "9:16".to_string();
    spec.front.render.contains_synthetic_media = false;
    spec.front.scenes[0].title = moment.title.clone();
    spec.front.scenes[0].narration.clear();
    spec.front.scenes[0].data_callout = None;
    spec.front.scenes[0].duration_sec = out_sec - in_sec;
    spec.front.scenes[0].footage = Some(topslate_spec::FootageSpec {
        file: footage.file.clone(),
        in_sec,
        out_sec,
        // A new clip starts with no pins: its window follows the subject.
        reframe: Vec::new(),
    });
    let mut placeholder = spec.clone();
    placeholder.front.schema_version = "1.0.0".to_string();
    placeholder.front.scenes[0].footage = None;
    placeholder.front.scenes[0].duration_sec = 6.0;
    placeholder.front.scenes[0].narration =
        "A placeholder scene until the clip is written in.".to_string();
    ProjectStore::create(dir, &placeholder).map_err(|e| Failure::Failed(e.to_string()))?;

    let staged = std::env::temp_dir().join(format!("studio-clip-{}", ulid::Ulid::generate()));
    fs::create_dir(&staged).map_err(|e| Failure::Failed(e.to_string()))?;
    let named = staged.join(&footage.file);
    let copied = fs::copy(source, &named).map_err(|e| Failure::Failed(e.to_string()));
    if let Err(error) = copied {
        let _ = fs::remove_dir_all(&staged);
        return Err(error);
    }
    let mut clip = ProjectStore::open(dir).map_err(|e| Failure::Failed(e.to_string()))?;
    if let Err(error) = topslate_pipeline::import_footage(
        &mut clip,
        ffmpeg,
        &named,
        &topslate_pipeline::free_disk_bytes,
    ) {
        let _ = fs::remove_dir_all(&staged);
        return Err(Failure::Failed(error.to_string()));
    }
    if !cues.is_empty() {
        clip.put_transcript(&footage.asset, cues, TranscriptSource::Transcribed)
            .map_err(|e| Failure::Failed(e.to_string()))?;
    }
    fs::write(dir.join("video.spec.md"), spec.to_markdown())
        .map_err(|e| Failure::Failed(e.to_string()))?;
    let applied = clip.apply_spec_from_disk();
    let _ = fs::remove_dir_all(&staged);
    applied.map_err(|e| Failure::Failed(e.to_string()))?;
    Ok(())
}

fn save(dir: &Path, moments: &[Moment]) -> Result<(), Failure> {
    let text = serde_json::to_string_pretty(moments).map_err(|e| Failure::Failed(e.to_string()))?;
    fs::write(dir.join(FILE), text).map_err(|e| Failure::Failed(e.to_string()))
}

fn load(dir: &Path) -> Result<Vec<Moment>, Failure> {
    let path = dir.join(FILE);
    let text = fs::read_to_string(&path).map_err(|_| {
        Failure::Usage(format!(
            "No highlights yet. Choose them with: topslate highlights {}",
            dir.display()
        ))
    })?;
    serde_json::from_str(&text).map_err(|e| {
        Failure::Failed(format!(
            "{} could not be read ({e}). Choose the highlights again.",
            path.display()
        ))
    })
}

fn clip_root(dir: &Path) -> PathBuf {
    let name = dir
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "project".to_string());
    let stem = name.strip_suffix(".topslate").unwrap_or(&name);
    dir.parent().unwrap_or(dir).join(format!("{stem}-clips"))
}

fn parse_range(text: &str) -> Result<(Flicks, Flicks), Failure> {
    let Some((low, high)) = text.split_once('-') else {
        return Err(Failure::Usage(
            "`--seconds` is a range like `30-60`: the shortest and longest a highlight may be, in seconds.".into(),
        ));
    };
    let parse = |part: &str| {
        part.parse::<f64>()
            .ok()
            .filter(|n| n.is_finite() && *n >= 0.0)
    };
    let (Some(min), Some(max)) = (parse(low), parse(high)) else {
        return Err(Failure::Usage(
            "`--seconds` is a range like `30-60`.".into(),
        ));
    };
    if min < 1.2 || max > 600.0 || min > max {
        return Err(Failure::Usage(
            "A highlight lasts between 1.2 and 600 seconds, and the first number is the shorter one (`30-60`).".into(),
        ));
    }
    let to = |seconds: f64| Flicks::from_millis((seconds * 1_000.0).round() as i64);
    Ok((to(min), to(max)))
}
