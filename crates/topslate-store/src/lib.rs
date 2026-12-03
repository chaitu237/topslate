//! A project on disk.
//!
//! A project is a folder: `project.db` (state, edit history, snapshots, asset
//! records, jobs and their costs, word timings, research), `video.spec.md` (the brief and script, readable and editable by
//! people), `media/` (files named by the hash of their bytes), and `cache/`,
//! `renders/`, `logs/`.

mod assets;
mod error;
mod history;
mod jobs;
mod media;
mod migrate;
mod probes;
mod schema;
mod snapshots;
mod spec_sync;
mod store;
mod transcripts;
mod work_lock;

pub use assets::{AssetOrigin, StoredAsset};
pub use error::StoreError;
pub use jobs::{JobRow, JobState};
pub use media::ProjectMedia;
pub use migrate::Migration;
pub use schema::SCHEMA_VERSION;
pub use snapshots::SnapshotInfo;
pub use spec_sync::SpecStatus;
pub use store::ProjectStore;
pub use transcripts::TranscriptSource;
pub use work_lock::{WorkLock, is_working};
