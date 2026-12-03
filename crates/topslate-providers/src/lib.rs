//! AI capabilities behind traits.
//!
//! Each capability says what a request would cost before it runs, and
//! reports what it did cost after. Results that are media are written
//! straight to a file the caller names; nothing large travels in memory or
//! in project state. Model names and prices come from the provider file, not
//! from code.

pub mod anthropic;
pub mod fake;
pub mod gemini;
pub mod media;
pub mod offline;
pub mod openai;
pub mod own;
pub mod pricing;
pub mod recipe;
pub mod registry;
pub mod schema;
pub mod sidecar;
mod stand_in_media;
mod types;

pub use media::{MediaMaker, MediaRequest, Poll};
pub use types::*;
