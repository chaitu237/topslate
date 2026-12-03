//! `make`: one picture, voice, music track, video, picture edit, lip sync or upscale, kept in the
//! project; and `resume`, which finishes the slow ones a stopped program left waiting.

use std::path::Path;

use topslate_core::{Aspect, Micros};
use topslate_jobs::{Caps, JobKind};
use topslate_pipeline::{EstimateLine, EstimateReport, OneOff};

use super::{engine, interrupt_on_ctrl_c, require_approval, watch};
use crate::args::{MakeWhat, Provider, Size, Spend};
use crate::output::{Failure, print_json};

/// What `topslate make` was asked for.
pub struct Asked<'a> {
    pub what: MakeWhat,
    pub prompt: Option<&'a str>,
    pub shape: Option<&'a str>,
    pub voice: Option<&'a str>,
    pub language: Option<&'a str>,
    pub image_size: Option<Size>,
    pub first_frame: Option<&'a Path>,
    pub last_frame: Option<&'a Path>,
    pub picture: Option<&'a Path>,
    pub video: Option<&'a Path>,
    pub sound: Option<&'a Path>,
    pub seconds: u32,
    pub price_only: bool,
}

/// The file a flag names, or a sentence saying the flag is needed.
fn needs<'a>(file: Option<&'a Path>, flag: &str, what: &str) -> Result<&'a Path, Failure> {
    file.ok_or_else(|| Failure::Usage(format!("{what} needs {flag} FILE.")))
}

pub async fn run(
    json: bool,
    dir: &Path,
    asked: &Asked<'_>,
    provider: &Provider,
    spend: &Spend,
) -> Result<(), Failure> {
    let (chosen, _) = super::models::resolve_models(provider, false).await?;
    let engine = engine(
        dir,
        &chosen,
        Caps {
            project: spend.project_cap,
            day: spend.day_cap,
        },
    )?;
    // Asking the price only changes nothing, so it may look while another program works.
    let _working = if asked.price_only {
        None
    } else {
        Some(super::hold(dir)?)
    };
    // The project's own choices, else the usual ones; a one-off changes none of them.
    let remembered = engine.remembered_options()?.unwrap_or_default();
    let words = || {
        asked
            .prompt
            .map(str::to_string)
            .ok_or_else(|| Failure::Usage("Give --prompt: the words to make it from.".into()))
    };
    let what = match asked.what {
        MakeWhat::Picture => OneOff::Picture {
            prompt: words()?,
            aspect: match asked.shape {
                None => engine.aspect(),
                Some("16:9") => Aspect::Landscape,
                Some("9:16") => Aspect::Vertical,
                Some(other) => {
                    return Err(Failure::Usage(format!(
                        "`{other}` is not a shape. Give 16:9 or 9:16."
                    )));
                }
            },
            size: asked
                .image_size
                .map(Into::into)
                .unwrap_or(remembered.image_size),
        },
        MakeWhat::Voice => OneOff::Voice {
            text: words()?,
            voice: asked
                .voice
                .map(str::to_string)
                .unwrap_or_else(|| remembered.voice.clone()),
            language: asked
                .language
                .map(str::to_string)
                .or(remembered.language.clone()),
        },
        MakeWhat::Music => OneOff::Music { prompt: words()? },
        MakeWhat::Video => OneOff::Video {
            prompt: words()?,
            first_frame: asked.first_frame.map(Path::to_path_buf),
            last_frame: asked.last_frame.map(Path::to_path_buf),
            duration_seconds: asked.seconds,
            aspect: match asked.shape {
                Some("9:16") => Aspect::Vertical,
                Some("16:9") => Aspect::Landscape,
                None => engine.aspect(),
                Some(other) => {
                    return Err(Failure::Usage(format!(
                        "`{other}` is not a shape. Give 16:9 or 9:16."
                    )));
                }
            },
        },
        MakeWhat::ImageEdit => OneOff::ImageEdit {
            prompt: words()?,
            picture: needs(asked.picture, "--picture", "A picture edit")?.to_path_buf(),
        },
        MakeWhat::Lipsync => OneOff::Lipsync {
            video: needs(asked.video, "--video", "A lip sync")?.to_path_buf(),
            sound: needs(asked.sound, "--sound", "A lip sync")?.to_path_buf(),
        },
        MakeWhat::Upscale => OneOff::Upscale {
            media: asked
                .picture
                .or(asked.video)
                .ok_or_else(|| {
                    Failure::Usage("An upscale needs --picture FILE or --video FILE.".into())
                })?
                .to_path_buf(),
        },
    };
    let price = engine.make_price(&what)?;
    let kind = match asked.what {
        MakeWhat::Picture => JobKind::Image,
        MakeWhat::Voice => JobKind::Speech,
        MakeWhat::Music => JobKind::Music,
        MakeWhat::Video => JobKind::Video,
        MakeWhat::ImageEdit => JobKind::ImageEdit,
        MakeWhat::Lipsync => JobKind::Lipsync,
        MakeWhat::Upscale => JobKind::Upscale,
    };
    let estimate = EstimateReport {
        lines: if price > Micros::ZERO {
            vec![EstimateLine {
                kind,
                count: 1,
                cost: price,
            }]
        } else {
            vec![]
        },
        total: price,
        seconds: 0,
    };
    if asked.price_only {
        if json {
            print_json(&serde_json::json!({ "estimate": estimate, "made": null }));
        } else {
            println!("It would cost {price}. Nothing was made.");
        }
        return Ok(());
    }
    require_approval(
        &estimate,
        spend.approve,
        &format!("topslate make {}", dir.display()),
    )?;
    watch(&engine);
    let cancel = interrupt_on_ctrl_c(&engine);
    let made = engine.make(&what).await.map_err(|e| {
        if cancel.is_cancelled() {
            Failure::Interrupted
        } else {
            e.into()
        }
    })?;
    if json {
        print_json(&serde_json::json!({ "estimate": estimate, "made": made }));
    } else {
        let again = if made.reused {
            " (made before; reused)"
        } else {
            ""
        };
        println!(
            "Made a {}{again}: {}. Spent {}.",
            made.kind,
            made.file.display(),
            made.spent
        );
    }
    Ok(())
}

pub async fn resume(json: bool, dir: &Path, provider: &Provider) -> Result<(), Failure> {
    let (chosen, _) = super::models::resolve_models(provider, false).await?;
    let engine = engine(dir, &chosen, Caps::default())?;
    let _working = super::hold(dir)?;
    watch(&engine);
    let finished = engine.resume_waiting().await?;
    if json {
        print_json(&serde_json::json!({ "finished": finished }));
    } else if finished.is_empty() {
        println!("Nothing was waiting at the provider.");
    } else {
        for made in &finished {
            println!("Finished a {}: {}.", made.kind, made.file.display());
        }
    }
    Ok(())
}
