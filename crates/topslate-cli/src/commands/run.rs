//! `run`: the whole way.

use std::path::Path;

use topslate_jobs::Caps;

use super::generate::{describe, failures};
use super::render::render;
use super::simple::{create, read_spec};
use super::{
    describe_report, engine_and_sidecars, interrupt_on_ctrl_c, options, preset_names,
    project_path_for, report_json, require_approval, watch,
};
use crate::args::{Make, Presets, Provider, Spend};
use crate::output::{Failure, print_json};

pub async fn run(
    json: bool,
    target: &Path,
    provider: &Provider,
    make: &Make,
    spend: &Spend,
    presets: &Presets,
) -> Result<(), Failure> {
    let (chosen, _) = super::models::resolve_models(provider, make.pictures.is_some()).await?;
    let provider = &chosen;
    let names = preset_names(presets)?;
    let project = if target.is_dir() {
        target.to_path_buf()
    } else {
        let spec = read_spec(target)?;
        let project = project_path_for(target);
        if !project.exists() {
            create(&project, &spec)?;
        } else if let Ok(existing) = topslate_store::ProjectStore::open(&project)
            && existing.spec().script_digest() != spec.script_digest()
        {
            eprintln!(
                "Note: {} already exists, so {} was not read again. To change the script, edit {}",
                project.display(),
                target.display(),
                project.join("video.spec.md").display()
            );
        }
        project
    };

    let (engine, sidecars) = engine_and_sidecars(
        &project,
        provider,
        Caps {
            project: spend.project_cap,
            day: spend.day_cap,
        },
        Some(make),
    )?;
    // Once the folder is known to be a project, and before anything is made.
    let _working = super::hold(&project)?;
    watch(&engine);
    let cancel = interrupt_on_ctrl_c(&engine);
    let options = options(make, &engine, provider)?;

    let estimate = engine.estimate(&options)?;
    super::refuse_offline_gaps(provider, &engine, &estimate)?;
    sidecars.start_for(&estimate)?;
    require_approval(
        &estimate,
        spend.approve,
        &format!("topslate run {}", target.display()),
    )?;
    let generated = engine.generate(&options).await.map_err(|e| {
        if cancel.is_cancelled() {
            Failure::Interrupted
        } else {
            e.into()
        }
    })?;
    if !generated.failed.is_empty() {
        return Err(Failure::Failed(failures(&generated)));
    }
    super::choose_captions(&engine, presets)?;
    let reports = render(&engine, &names, &cancel, false).await?;

    if json {
        let list: Vec<_> = reports.iter().map(report_json).collect();
        print_json(&serde_json::json!({
            "project": project,
            "estimate": estimate,
            "generate": generated,
            "renders": list,
        }));
    } else {
        println!("{}", describe(&generated));
        for report in &reports {
            print!("{}", describe_report(report));
        }
    }
    if reports.iter().all(|r| r.passed()) {
        Ok(())
    } else {
        Err(Failure::Failed(
            "A finished video did not pass its checks; see above.".to_string(),
        ))
    }
}
