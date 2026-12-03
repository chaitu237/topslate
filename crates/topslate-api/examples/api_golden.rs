//! `api_golden STUDIO SPEC`: makes a project with the program, asks the door to run a priced
//! `generate` with no approval, and prints what came back as one line of JSON. It is the measurement
//! behind golden case E2: the door stops the spend, shows the price, and spends nothing.

use std::path::PathBuf;
use std::process::Command;

use serde_json::json;
use topslate_api::{Answer, Api};

fn main() {
    let mut args = std::env::args().skip(1);
    let (studio, spec) = (
        PathBuf::from(args.next().expect("the topslate program")),
        PathBuf::from(args.next().expect("a spec file")),
    );
    let folder = std::env::temp_dir().join(format!("topslate-api-golden-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a temporary folder");
    let project = folder.join("p.topslate");
    let made = Command::new(&studio)
        .arg("new")
        .arg(&project)
        .arg("--spec")
        .arg(&spec)
        .output()
        .expect("the program starts");
    assert!(made.status.success(), "the project was not made");
    let api = Api::new(studio);
    let dir = project.to_string_lossy().into_owned();
    let asked = api
        .run("generate", &[dir.clone(), "--stand-in=priced".into()], None)
        .expect("the door answers");
    let (needs_yes, estimate) = match asked {
        Answer::NeedsYes { estimate, .. } => (true, estimate.0),
        _ => (false, 0),
    };
    let jobs = match api.run("status", &[dir], None) {
        Ok(Answer::Done(status)) => status["jobs"].as_array().map_or(0, Vec::len),
        _ => usize::MAX,
    };
    let _ = std::fs::remove_dir_all(&folder);
    println!(
        "{}",
        json!({ "needs_yes": needs_yes, "estimate_micros": estimate, "jobs_after": jobs })
    );
}
