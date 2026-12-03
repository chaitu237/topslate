//! `topslate mcp`: serve the studio to an AI agent over MCP.

use std::path::PathBuf;

use topslate_core::Micros;
use topslate_mcp::{Roots, Runner};

use crate::output::Failure;

pub async fn run(roots: &[PathBuf], max_approve: Micros, level: u8) -> Result<(), Failure> {
    let level = topslate_mcp::Level::from_number(level)
        .ok_or_else(|| Failure::Usage(format!("`{level}` is not an autonomy level")))?;
    let roots = Roots::new(roots).map_err(|e| Failure::Usage(e.to_string()))?;
    let program = std::env::current_exe().map_err(|e| {
        Failure::Failed(format!(
            "this program cannot find itself to run its commands: {e}"
        ))
    })?;
    // Standard output belongs to the protocol from here on; this line goes to standard error.
    eprintln!(
        "topslate mcp: serving at level {} ({}); each call may approve up to {max_approve}",
        level.number(),
        level.name()
    );
    let runner = Runner::new(program, roots, max_approve).at_level(level);
    topslate_mcp::serve_stdio(runner)
        .await
        .map_err(Failure::Failed)
}
