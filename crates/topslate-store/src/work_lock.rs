//! One program at a time works on a project. A program that makes things for a project (and may pay
//! for them) holds this lock while it works; a second is refused, and anyone can ask whether a
//! project is being worked on (the Queue screen tells running from stopped this way). The system
//! lets go of the lock when the program ends, however it ends, so a crash never leaves it held.

use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};

use crate::error::StoreError;

const FILE: &str = "work.lock";

fn path(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

/// Held while a program works on a project; let go when dropped.
#[derive(Debug)]
pub struct WorkLock {
    _file: File,
}

impl WorkLock {
    /// Takes the lock, or says in words that another program holds it.
    pub fn take(dir: &Path) -> Result<WorkLock, StoreError> {
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path(dir))?;
        match file.try_lock() {
            Ok(()) => Ok(WorkLock { _file: file }),
            Err(TryLockError::WouldBlock) => Err(StoreError::Busy(format!(
                "Another program is working on this project ({}). Wait for it to finish, then try again.",
                dir.display()
            ))),
            Err(TryLockError::Error(e)) => Err(StoreError::Io(e)),
        }
    }
}

/// Whether a program is working on the project now. Looking takes nothing and changes nothing.
pub fn is_working(dir: &Path) -> bool {
    let Ok(file) = File::open(path(dir)) else {
        return false;
    };
    matches!(file.try_lock_shared(), Err(TryLockError::WouldBlock))
}
