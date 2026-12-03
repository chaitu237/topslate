//! `generate`.

use std::path::Path;

use topslate_core::Mismatch;
use topslate_jobs::Caps;
use topslate_pipeline::GenerateReport;

use super::{engine_and_sidecars, interrupt_on_ctrl_c, options, require_approval, watch};
use crate::args::{Make, Provider, Spend};
use crate::output::{Failure, print_json};

pub async fn run(
    json: bool,
    dir: &Path,
    provider: &Provider,
    make: &Make,
    spend: &Spend,
) -> Result<(), Failure> {
    let (chosen, _) = super::models::resolve_models(provider, make.pictures.is_some()).await?;
    let provider = &chosen;
    let (engine, sidecars) = engine_and_sidecars(
        dir,
        provider,
        Caps {
            project: spend.project_cap,
            day: spend.day_cap,
        },
        Some(make),
    )?;
    // Once the folder is known to be a project, and before anything is made.
    let _working = super::hold(dir)?;
    watch(&engine);
    let cancel = interrupt_on_ctrl_c(&engine);
    let options = options(make, &engine, provider)?;
    let estimate = engine.estimate(&options)?;
    super::refuse_offline_gaps(provider, &engine, &estimate)?;
    sidecars.start_for(&estimate)?;
    require_approval(
        &estimate,
        spend.approve,
        &format!("topslate generate {}", dir.display()),
    )?;
    let report = engine.generate(&options).await.map_err(|e| {
        if cancel.is_cancelled() {
            Failure::Interrupted
        } else {
            e.into()
        }
    })?;
    if json {
        print_json(&serde_json::json!({ "estimate": estimate, "generate": report }));
    } else {
        println!("{}", describe(&report));
    }
    if report.failed.is_empty() {
        Ok(())
    } else {
        Err(Failure::Failed(failures(&report)))
    }
}

pub(super) fn describe(report: &GenerateReport) -> String {
    let mut text = format!(
        "Made {} things, reused {}, spent {}.",
        report.made, report.reused, report.spent
    );
    for scene in &report.clamped {
        text.push_str(&format!(
            "\n{scene}: the voice is longer than the longest allowed scene and was cut to fit."
        ));
    }
    for (scene, found) in &report.voice_checks {
        text.push_str(&format!(
            "\n{scene}: the voice may not match the script. The captions show the script. {}",
            found
                .iter()
                .map(describe_mismatch)
                .collect::<Vec<_>>()
                .join(" ")
        ));
    }
    text
}

fn describe_mismatch(found: &Mismatch) -> String {
    match found {
        Mismatch::Missing { word } => format!("Not heard: \"{word}\"."),
        Mismatch::Changed {
            script,
            heard,
            number: true,
        } => format!("Number: the script says \"{script}\", heard \"{heard}\"."),
        Mismatch::Changed { script, heard, .. } => {
            format!("The script says \"{script}\", heard \"{heard}\".")
        }
        Mismatch::Extra { heard } => format!("Heard \"{heard}\", which the script does not have."),
    }
}

pub(super) fn failures(report: &GenerateReport) -> String {
    let mut text = String::from("Some work did not finish:");
    for (scene, reason) in &report.failed {
        text.push_str(&format!("\n  - {scene}: {reason}"));
    }
    text.push_str("\nRun the same command again to retry only what failed.");
    text
}
