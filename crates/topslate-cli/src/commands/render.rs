//! `render`.

use std::path::Path;
use std::sync::Arc;

use topslate_export::Cancel;
use topslate_pipeline::Engine;

use super::{
    describe_report, interrupt_on_ctrl_c, offline_engine, preset_names, report_json, watch,
};
use crate::args::Presets;
use crate::output::{Failure, print_json};

pub async fn run(json: bool, dir: &Path, presets: &Presets, copy: bool) -> Result<(), Failure> {
    let names = preset_names(presets)?;
    let engine = offline_engine(dir)?;
    super::choose_captions(&engine, presets)?;
    watch(&engine);
    let cancel = interrupt_on_ctrl_c(&engine);
    let reports = render(&engine, &names, &cancel, copy).await?;
    if json {
        let list: Vec<_> = reports.iter().map(report_json).collect();
        print_json(&serde_json::json!({ "renders": list }));
    } else {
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

/// Renders, printing progress lines (`render <preset> <done>/<total>`) on
/// standard error.
pub(super) async fn render(
    engine: &Arc<Engine>,
    names: &[String],
    cancel: &Cancel,
    copy: bool,
) -> Result<Vec<topslate_export::ExportReport>, Failure> {
    let progress = Arc::new(|preset: &str, done: u64, total: u64| {
        if done == 1 || done.is_multiple_of(24) || done == total {
            eprintln!("render {preset} {done}/{total}");
        }
    });
    engine
        .render_with_copy(names, cancel, progress, copy)
        .await
        .map_err(|e| {
            if cancel.is_cancelled() {
                Failure::Interrupted
            } else {
                e.into()
            }
        })
}
