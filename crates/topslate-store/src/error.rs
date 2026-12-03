use std::path::PathBuf;

use topslate_core::EditError;
use topslate_spec::SpecError;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("`{0}` already exists")]
    AlreadyExists(PathBuf),
    #[error("`{0}` is not a project folder")]
    NotAProject(PathBuf),
    #[error(
        "this project was saved by a newer version (format {found}); this version reads up to format {supported}"
    )]
    NewerSchema { found: u32, supported: u32 },
    #[error(
        "the project changed since it was read (expected revision {expected}, found {actual}); reload and try again"
    )]
    StaleRevision { expected: u64, actual: u64 },
    #[error(
        "the spec file was changed outside the app and that change has not been accepted; accept it (or put the file back) before editing"
    )]
    SpecChangedOnDisk,
    #[error(transparent)]
    Edit(#[from] EditError),
    #[error("the spec file is not valid: {0}")]
    Spec(#[from] SpecError),
    #[error("the project database reported an error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("a file operation failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("there is no snapshot `{0}`")]
    SnapshotNotFound(String),
    /// Another program is working on the project; the sentence says so.
    #[error("{0}")]
    Busy(String),
    #[error("the project data is damaged: {0}")]
    Corrupt(String),
}
