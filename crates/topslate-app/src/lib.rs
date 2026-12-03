//! What the desktop app's preview shows, without the window.
//!
//! The preview draws with the same function as the export, so what a person
//! sees is what will be written. This crate holds no state of its own: it is
//! handed a project and a time and gives back a frame.

pub mod preview;
pub mod sound;
pub mod source;
pub mod timeline;

pub use preview::{Played, Preview, PreviewSize};
pub use source::{ProjectSource, ScriptOnDisk, SourceError};
