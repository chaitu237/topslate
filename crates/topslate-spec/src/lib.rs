//! The spec file (`video.spec.md`): the written brief and script of a video.
//!
//! This crate turns the file's text into a [`VideoSpec`] and back, computes
//! the two digests that decide what an edit invalidates, and records approval.
//! It never touches the disk; callers hand it text.

mod approval;
mod convert;
mod digest;
mod document;

pub use convert::{FootageFiles, no_files};
pub use digest::Digest;
pub use document::{
    Approval, ApprovalStatus, FootageSpec, Frontmatter, ReframeSpec, Render, SUPPORTED_MAJOR,
    SceneSpec, Schedule, SpecError, VideoSpec,
};
