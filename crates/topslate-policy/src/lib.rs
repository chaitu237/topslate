//! One function decides every action: `decide`.
//!
//! An action says what it does (its effects); a context says what the level, the spending room, the
//! approval and the standing permissions are; the answer is `Allow`, `Ask` (a person's yes would
//! make it allowed) or `Refuse` (nothing the agent says, and no approval, changes it). The crate is
//! pure: it reads no file, no ledger and no clock, so every front end can call it and every answer
//! can be tested as a table. Resolving paths is the folder guard's job; the policy acts on its answer.

mod decide;
mod registry;
mod types;

pub use decide::decide;
pub use registry::{declared, declared_commands, describe_effects};
pub use types::*;
