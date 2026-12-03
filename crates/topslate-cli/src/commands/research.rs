//! `research`.

use std::path::Path;

use topslate_jobs::Caps;

use super::{engine, interrupt_on_ctrl_c, require_approval, watch};
use crate::args::{Provider, Spend};
use crate::output::{Failure, print_json};

pub async fn run(
    json: bool,
    dir: &Path,
    scenes: u32,
    seconds: u32,
    provider: &Provider,
    spend: &Spend,
) -> Result<(), Failure> {
    if provider.offline && provider.stand_in.is_none() && provider.text_provider.is_none() {
        return Err(Failure::Usage(
            "With --offline, research and the script need a text model on this computer: add --text-provider local (docs/guide/local-text.md).".into(),
        ));
    }
    let (chosen, _) = super::models::resolve_models(provider, false).await?;
    let provider = &chosen;
    if let Some(name) = &provider.text_provider {
        eprintln!(
            "Note: research from `{name}` cannot search the web, so its statements have no sources."
        );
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

    let total = engine.research_estimate(scenes, seconds)?;
    let estimate = topslate_pipeline::EstimateReport {
        lines: if total > topslate_core::Micros::ZERO {
            vec![topslate_pipeline::EstimateLine {
                kind: topslate_jobs::JobKind::Research,
                count: 1,
                cost: total,
            }]
        } else {
            vec![]
        },
        total,
        seconds: 0,
    };
    require_approval(
        &estimate,
        spend.approve,
        &format!("topslate research {}", dir.display()),
    )?;

    let report = engine.research(scenes, seconds).await.map_err(|e| {
        if cancel.is_cancelled() {
            Failure::Interrupted
        } else {
            e.into()
        }
    })?;
    if json {
        print_json(&serde_json::json!({ "estimate": estimate, "research": report }));
    } else {
        println!(
            "Researched {} claims ({} without a source) and proposed {} scenes. Spent {}.",
            report.claims, report.unsourced, report.scenes_written, report.spent
        );
        for warning in &report.warnings {
            println!("note: {warning}");
        }
        println!("The script is in {}.", dir.join("video.spec.md").display());
    }
    Ok(())
}
