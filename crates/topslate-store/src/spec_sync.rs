//! Noticing and accepting changes people make to the spec file by hand.

use std::fs;
use std::io::ErrorKind;

use topslate_core::EditError;
use topslate_spec::VideoSpec;

use crate::error::StoreError;
use crate::schema::SPEC_FILE;
use crate::store::{HistoryChange, ProjectStore, Step};

/// How the spec file on disk compares with the spec the project holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpecStatus {
    InSync,
    /// The file is valid and differs. Nothing is applied until asked.
    ChangedOnDisk,
    /// The file cannot be read as a spec. The message says why.
    InvalidOnDisk(String),
    Missing,
}

impl ProjectStore {
    /// Compares the spec file with the project. Never changes anything.
    pub fn spec_status(&self) -> Result<SpecStatus, StoreError> {
        let text = match fs::read_to_string(self.dir.join(SPEC_FILE)) {
            Ok(text) => text,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(SpecStatus::Missing),
            Err(e) if e.kind() == ErrorKind::InvalidData => {
                return Ok(SpecStatus::InvalidOnDisk(
                    "the file is not valid text".to_string(),
                ));
            }
            Err(e) => return Err(e.into()),
        };
        Ok(match VideoSpec::parse(&text) {
            Err(e) => SpecStatus::InvalidOnDisk(e.to_string()),
            Ok(on_disk) if on_disk == self.spec => SpecStatus::InSync,
            Ok(_) => SpecStatus::ChangedOnDisk,
        })
    }

    /// The spec the next piece of work will follow: the file on disk when it reads as a spec (a
    /// hand edit is taken before any work), else the one the project holds. Never changes anything.
    pub fn spec_to_follow(&self) -> Result<VideoSpec, StoreError> {
        Ok(match self.spec_status()? {
            SpecStatus::ChangedOnDisk => {
                VideoSpec::parse(&fs::read_to_string(self.dir.join(SPEC_FILE))?)?
            }
            _ => self.spec.clone(),
        })
    }

    /// Takes the spec file as the new truth. A change to the script becomes
    /// one undoable edit; a change elsewhere (schedule, platforms, approval)
    /// is accepted without one. An invalid file is an error and changes nothing.
    pub fn apply_spec_from_disk(&mut self) -> Result<u64, StoreError> {
        let text = fs::read_to_string(self.dir.join(SPEC_FILE))?;
        let on_disk = VideoSpec::parse(&text)?;
        let command = on_disk.to_replace_script(&self.project, &|name| self.footage_file(name))?;
        let step = match topslate_core::apply(&self.project, &command) {
            Ok(applied) => Step {
                project: applied.project,
                spec: Some(on_disk),
                write_spec_file: false,
                history: HistoryChange::Append {
                    command: Box::new(command),
                    inverse: Box::new(applied.inverse),
                },
            },
            Err(EditError::NoChange) => Step {
                project: self.project.clone(),
                spec: Some(on_disk),
                write_spec_file: false,
                history: HistoryChange::Keep,
            },
            Err(e) => return Err(e.into()),
        };
        self.commit(self.revision, step)
    }
}
