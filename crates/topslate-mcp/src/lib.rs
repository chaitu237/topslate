//! What an agent may ask of the studio over MCP. This crate has no protocol in it: it holds the
//! folders an agent may reach, the checks on every argument, and the real `topslate` command each
//! tool runs. The protocol is wired on top of it elsewhere.

pub mod call;
pub mod execute;
pub mod guard;
pub mod runner;
pub mod server;
pub mod spec;

pub use call::{CallError, CommandLine, Tool, ToolArgs, command_line};
pub use call::{check_policy, command_line_at};
pub use execute::{Executed, ToolSpec, execute, tool_specs};
pub use guard::{GuardError, Project, Roots};
pub use runner::{Outcome, Runner};
pub use server::serve_stdio;
pub use spec::MAX_SPEC_BYTES;
pub use topslate_policy::Level;
