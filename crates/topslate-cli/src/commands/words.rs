//! `transcribe`, `transcript` and `cut`: the words heard in the creator's own videos.

use std::path::Path;

use topslate_core::transcript::{CutError, HeardWord, Select, heard_words, plan_cut};
use topslate_core::{AssetHash, Flicks, WordCue};
use topslate_jobs::Caps;
use topslate_store::{ProjectStore, SpecStatus, StoreError};

use super::{engine_and_sidecars, interrupt_on_ctrl_c, require_approval, watch};
use crate::args::{Make, Provider, Spend};
use crate::output::{Failure, print_json, seconds};

fn seconds_of(time: Flicks) -> f64 {
    time.to_millis() as f64 / 1_000.0
}

/// Hears the words of every imported video, with the local recogniser unless another is named.
pub async fn transcribe(
    json: bool,
    dir: &Path,
    provider: &Provider,
    recogniser: Option<&str>,
    language: Option<&str>,
    allow_unlisted_model: bool,
    spend: &Spend,
) -> Result<(), Failure> {
    let data = super::data()?;
    // The same choices `generate` takes, with only the recogniser set: the local one by
    // default, and never a voice.
    let recogniser_name = recogniser.unwrap_or(&data.footage.recogniser).to_string();
    // A sidecar hears the words on this computer and costs nothing, so no cloud key is
    // loaded. `default` is the provider's own recogniser: that one is paid and still
    // asks for the key, then shows the price.
    let mut provider = provider.clone();
    if provider.stand_in.is_none() && recogniser_name != "default" {
        provider.offline = true;
    }
    let make = Make {
        voice: None,
        language: language.map(str::to_string),
        image_size: None,
        pictures: None,
        voices: None,
        no_music: false,
        music: false,
        no_transcribe: false,
        transcribe: false,
        voice_check: None,
        voice_provider: Some("default".to_string()),
        recogniser: Some(recogniser_name),
        allow_unlisted_model,
    };
    let (engine, sidecars) = engine_and_sidecars(
        dir,
        &provider,
        Caps {
            project: spend.project_cap,
            day: spend.day_cap,
        },
        Some(&make),
    )?;
    watch(&engine);
    let cancel = interrupt_on_ctrl_c(&engine);
    let language = make.language.clone();
    let estimate = engine.estimate_footage_words(&language)?;
    sidecars.start_for(&estimate)?;
    require_approval(
        &estimate,
        spend.approve,
        &format!("topslate transcribe {}", dir.display()),
    )?;
    let report = engine.transcribe_footage(language).await.map_err(|e| {
        if cancel.is_cancelled() {
            Failure::Interrupted
        } else {
            e.into()
        }
    })?;
    if json {
        print_json(&serde_json::to_value(&report).unwrap_or_default());
        return Ok(());
    }
    if report.videos.is_empty() {
        println!(
            "There are no videos in this project yet. Add one with: topslate import {} FILE",
            dir.display()
        );
        return Ok(());
    }
    for video in &report.videos {
        match &video.note {
            Some(note) => println!("{}: not heard, because {note}.", video.name),
            None => println!(
                "{}: {} words heard in {} ({}).",
                video.name,
                video.words,
                seconds(video.length),
                if video.pieces == 1 {
                    "one piece".to_string()
                } else {
                    format!("{} pieces", video.pieces)
                }
            ),
        }
    }
    println!(
        "Heard {} pieces now, reused {}, spent {}. See the words with: topslate transcript {}",
        report.made,
        report.reused,
        report.spent,
        dir.display()
    );
    Ok(())
}

/// The project, with a hand edit to its spec file taken in first.
pub(crate) fn open(dir: &Path) -> Result<ProjectStore, Failure> {
    let mut store = ProjectStore::open(dir).map_err(|e| match e {
        StoreError::NotAProject(path) => {
            Failure::Usage(format!("`{}` is not a project folder.", path.display()))
        }
        other => Failure::Failed(other.to_string()),
    })?;
    let unusable = |why: String| {
        Failure::Usage(format!(
            "The spec file in the project cannot be used, so nothing was changed: {why}"
        ))
    };
    match store.spec_status().map_err(failed)? {
        SpecStatus::ChangedOnDisk => {
            store
                .apply_spec_from_disk()
                .map_err(|e| unusable(e.to_string()))?;
        }
        SpecStatus::InvalidOnDisk(reason) => return Err(unusable(reason)),
        SpecStatus::InSync | SpecStatus::Missing => {}
    }
    Ok(store)
}

fn failed(e: StoreError) -> Failure {
    Failure::Failed(e.to_string())
}

/// The heard words of the project's clips, or what to do to have some.
pub(crate) fn words_of(store: &ProjectStore, dir: &Path) -> Result<Vec<HeardWord>, Failure> {
    let project = store.project();
    if project.sequence.scenes.iter().all(|s| s.footage.is_none()) {
        return Err(Failure::Usage(
            "No scene of this project is a clip of footage, so there are no heard words. A scene becomes a clip with `footage: { file, in, out }` in the spec file (see spec/SPEC.md)."
                .to_string(),
        ));
    }
    let words = heard_words(project, &|asset: &AssetHash| -> Option<Vec<WordCue>> {
        store.transcript(asset).ok().flatten().map(|(cues, _)| cues)
    });
    if words.is_empty() {
        return Err(Failure::Usage(format!(
            "No words have been heard in this project's footage yet. Hear them with: topslate transcribe {}",
            dir.display()
        )));
    }
    Ok(words)
}

fn word_json(word: &HeardWord) -> serde_json::Value {
    serde_json::json!({
        "number": word.number,
        "scene": word.scene.as_str(),
        "word": word.word,
        "start": seconds_of(word.start),
        "end": seconds_of(word.end),
        "source_start": seconds_of(word.source_start),
        "source_end": seconds_of(word.source_end),
    })
}

pub fn transcript(json: bool, dir: &Path) -> Result<(), Failure> {
    let store = open(dir)?;
    let words = words_of(&store, dir)?;
    let total = store.project().sequence.total_duration();
    if json {
        print_json(&serde_json::json!({
            "words": words.iter().map(word_json).collect::<Vec<_>>(),
            "seconds": seconds_of(total),
        }));
        return Ok(());
    }
    let mut scene = None;
    for word in &words {
        if scene != Some(&word.scene) {
            println!("{}:", word.scene);
            scene = Some(&word.scene);
        }
        println!(
            "{:>5}  {:>8}  {}",
            word.number,
            format!("{:.2}", seconds_of(word.start)),
            word.word
        );
    }
    println!(
        "{} words; the video is {} long. Cut some with: topslate cut {} --words FROM-TO",
        words.len(),
        seconds(total),
        dir.display()
    );
    Ok(())
}

/// `120-145`, or one number.
fn word_range(text: &str) -> Result<Select, Failure> {
    let wrong = || {
        Failure::Usage(format!(
            "`{text}` is not a range of words. Give the first and last number, as in `--words 120-145` (or one number); `topslate transcript` shows the numbers."
        ))
    };
    let (from, to) = text.split_once('-').unwrap_or((text, text));
    Ok(Select::Words {
        from: from.trim().parse().map_err(|_| wrong())?,
        to: to.trim().parse().map_err(|_| wrong())?,
    })
}

pub fn cut(
    json: bool,
    dir: &Path,
    ranges: &[String],
    pauses_over: Option<f64>,
    fillers: bool,
) -> Result<(), Failure> {
    let mut selects = ranges
        .iter()
        .map(|r| word_range(r))
        .collect::<Result<Vec<_>, _>>()?;
    if let Some(longest) = pauses_over {
        if !longest.is_finite() || !(0.0..=3_600.0).contains(&longest) {
            return Err(Failure::Usage(
                "--pauses-over takes a number of seconds, such as 0.8.".to_string(),
            ));
        }
        selects.push(Select::PausesOver(Flicks::from_millis(
            (longest * 1_000.0).round() as i64,
        )));
    }
    if fillers {
        selects.push(Select::Fillers);
    }
    if selects.is_empty() {
        return Err(Failure::Usage(
            "Say what to cut: --words FROM-TO (numbers from `topslate transcript`), --pauses-over SECONDS, or --fillers. They can be given together."
                .to_string(),
        ));
    }
    let data = super::data()?;
    let mut store = open(dir)?;
    let words = words_of(&store, dir)?;
    let before = store.project().sequence.total_duration();
    let plan = plan_cut(store.project(), &words, &selects, &data.fillers.rules()).map_err(|e| {
        let more = match e {
            CutError::NothingToCut => {
                " Nothing matched, or every cut would have left a piece shorter than 1.2 seconds (a scene cannot be shorter), so it was kept back. Nothing was changed."
            }
            CutError::NoSuchWords { .. } => " `topslate transcript` shows the numbers.",
            _ => "",
        };
        Failure::Usage(format!("The cut was not made: {e}.{more}"))
    })?;
    let revision = store.revision();
    store
        .apply(plan.command.clone(), revision)
        .map_err(|e| match e {
            StoreError::Edit(e) => Failure::Usage(format!("The cut was not made: {e}.")),
            other => failed(other),
        })?;
    let after = store.project().sequence.total_duration();
    // A list no speaker has read may take a real word for a filler: say so every time it is used.
    let unchecked = data.fillers.unchecked();
    let warn = fillers && !unchecked.is_empty();
    if json {
        print_json(&serde_json::json!({
            "removed": plan.removed.iter().map(|r| serde_json::json!({
                "scene": r.scene.as_str(),
                "source_from": seconds_of(r.source_from),
                "source_to": seconds_of(r.source_to),
                "words": r.words,
            })).collect::<Vec<_>>(),
            "removed_seconds": seconds_of(plan.removed_total),
            "kept_back": plan.kept_back,
            "seconds_before": seconds_of(before),
            "seconds": seconds_of(after),
            "scenes": store.project().sequence.scenes.len(),
            "unchecked_filler_lists": if warn { unchecked.clone() } else { Vec::new() },
        }));
        return Ok(());
    }
    println!(
        "Cut {} from {} places: the video was {} and is now {}, in {} scenes.",
        seconds(plan.removed_total),
        plan.removed.len(),
        seconds(before),
        seconds(after),
        store.project().sequence.scenes.len()
    );
    if plan.kept_back > 0 {
        println!(
            "{} cuts were kept back: each would have left a piece shorter than 1.2 seconds.",
            plan.kept_back
        );
    }
    if warn {
        println!(
            "Note: the filler list for `{}` has not been checked by a speaker of the language yet, so look at the result.",
            unchecked.join("`, `")
        );
    }
    println!("Take this back with: topslate undo {}", dir.display());
    Ok(())
}
