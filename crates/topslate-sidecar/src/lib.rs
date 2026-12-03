//! A local model runs as a separate program, a *sidecar*, and the studio talks to it in JSON, one
//! object a line, over the sidecar's standard input and output (`docs/dev/sidecar-protocol.md`).
//!
//! The limits are TopSlate's, not the sidecar's: how long it may take to start and to answer, how
//! long an answer may be, how much memory it may say it needs. A sidecar that breaks any of them, or
//! says something that is not the protocol, is killed with everything it started, and nothing is
//! left running. This crate downloads nothing and opens no network connection.

mod protocol;
mod run;
pub mod standin;
pub mod whisper;

pub use protocol::{Hello, Kind, ModelFile, PROTOCOL_VERSION, Word};
pub use run::{Limits, Sidecar, SidecarError, Speech};
