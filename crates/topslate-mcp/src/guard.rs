//! The folders an agent may reach.
//!
//! A path an agent sends is made absolute, every link in it is resolved, and the result is compared
//! with each allowed folder by whole path components (`Path::starts_with`, so `/work/a` does not
//! admit `/work/ab`). It is checked again at the moment of use, because a link can be swapped in
//! between. That narrows the gap between checking and using a path; it cannot close it, and
//! nothing here claims it does.

use std::fs;
use std::path::{Path, PathBuf};

/// The file whose presence makes a folder a project (written by `topslate-store`).
const PROJECT_MARKER: &str = "project.db";
/// The brief and script inside a project.
pub const SPEC_FILE: &str = "video.spec.md";

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum GuardError {
    /// The message is for the agent: it never names where a link leads.
    #[error("{0}")]
    Refused(String),
}

fn refuse<T>(text: impl Into<String>) -> Result<T, GuardError> {
    Err(GuardError::Refused(text.into()))
}

const OUTSIDE: &str = "is not a project inside a folder this server may use";

/// A project folder that passed the guard. The path is absolute with every link resolved.
#[derive(Debug, Clone)]
pub struct Project {
    path: PathBuf,
}

impl Project {
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// The folders a server may use, each absolute with links resolved.
#[derive(Debug, Clone)]
pub struct Roots {
    roots: Vec<PathBuf>,
}

impl Roots {
    /// At least one folder, each of which must exist.
    pub fn new(roots: &[PathBuf]) -> Result<Roots, GuardError> {
        if roots.is_empty() {
            return refuse("at least one folder to use is needed");
        }
        let mut resolved = Vec::new();
        for root in roots {
            match fs::canonicalize(root) {
                Ok(path) if path.is_dir() => resolved.push(path),
                _ => return refuse(format!("`{}` is not a folder that exists", root.display())),
            }
        }
        Ok(Roots { roots: resolved })
    }

    fn inside(&self, path: &Path) -> bool {
        self.roots.iter().any(|root| path.starts_with(root))
    }

    /// A project the agent named, by a path that is absolute or relative to the first folder.
    pub fn project(&self, given: &str) -> Result<Project, GuardError> {
        if given.trim().is_empty() {
            return refuse("a project path is needed");
        }
        let wanted = Path::new(given);
        let absolute = if wanted.is_absolute() {
            wanted.to_path_buf()
        } else {
            self.roots[0].join(wanted)
        };
        // One answer for a path that does not exist and a path that is outside, so a refusal never
        // tells an agent what is on the computer beyond its folders.
        let path = match fs::canonicalize(&absolute) {
            Ok(path) if self.inside(&path) => path,
            _ => return refuse(format!("`{given}` {OUTSIDE}")),
        };
        if !path.is_dir() || !path.join(PROJECT_MARKER).is_file() {
            return refuse(format!("`{given}` is not a project folder"));
        }
        Ok(Project { path })
    }

    /// The same checks again, at the moment the project is used. The project must still resolve to
    /// the same place, inside the folders, and still be a project.
    pub fn recheck(&self, project: &Project) -> Result<(), GuardError> {
        match fs::canonicalize(&project.path) {
            Ok(now)
                if now == project.path
                    && self.inside(&now)
                    && now.join(PROJECT_MARKER).is_file() =>
            {
                Ok(())
            }
            _ => refuse("the project changed while it was being used, so nothing was done"),
        }
    }

    /// The project's spec file, checked again now: a regular file that still resolves to a place
    /// inside the project itself.
    pub fn spec_file(&self, project: &Project) -> Result<PathBuf, GuardError> {
        self.recheck(project)?;
        let path = project.path.join(SPEC_FILE);
        match fs::canonicalize(&path) {
            Ok(real) if real.starts_with(&project.path) && real.is_file() => Ok(path),
            _ => refuse("the project's spec file is missing or is not inside the project"),
        }
    }
}
