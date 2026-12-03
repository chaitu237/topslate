//! Reading and writing a project's spec file: the one file an agent may change by hand.
//!
//! Nothing else in a project can be read or written from here. A write is checked as a spec before
//! anything is touched, and replaces the file whole (written beside, flushed, renamed), so a
//! crash or a bad edit never leaves half a script. The temporary file is created new and never
//! through a link.

use std::fs;
use std::io::Write;

use topslate_spec::VideoSpec;

use crate::call::CallError;
use crate::guard::{Project, Roots, SPEC_FILE};

/// The largest spec accepted or returned.
pub const MAX_SPEC_BYTES: usize = 1 << 20;

fn refuse<T>(text: impl Into<String>) -> Result<T, CallError> {
    Err(CallError::Refused(text.into()))
}

/// The spec as it is on disk now.
pub fn read(roots: &Roots, project: &Project) -> Result<String, CallError> {
    let path = roots.spec_file(project)?;
    let bytes = fs::read(&path)
        .map_err(|e| CallError::Refused(format!("the spec could not be read: {e}")))?;
    if bytes.len() > MAX_SPEC_BYTES {
        return refuse("the spec is larger than 1 MB, which is more than this server will return");
    }
    String::from_utf8(bytes).or_else(|_| refuse("the spec is not text"))
}

/// Replaces the spec with `content`, if `content` is a valid spec within the size limit.
pub fn write(roots: &Roots, project: &Project, content: &str) -> Result<(), CallError> {
    if content.len() > MAX_SPEC_BYTES {
        return refuse("the spec is larger than 1 MB, so nothing was written");
    }
    if let Err(e) = VideoSpec::parse(content) {
        return refuse(format!(
            "that text is not a valid spec, so nothing was written: {e}"
        ));
    }
    // Checked now, as late as possible, and again by `spec_file`.
    let path = roots.spec_file(project)?;
    let temporary = project.path().join(format!(".{SPEC_FILE}.writing"));
    let written = (|| {
        // Whatever is at the temporary name (a leftover from a crash, or a link someone planted) is
        // removed itself, never followed, and the new file must not exist: `create_new` fails rather
        // than write through a link that appeared in between.
        match fs::remove_file(&temporary) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        file.write_all(content.as_bytes())?;
        file.sync_all()?;
        fs::rename(&temporary, &path)
    })();
    if let Err(e) = written {
        let _ = fs::remove_file(&temporary);
        return refuse(format!("the spec could not be written: {e}"));
    }
    Ok(())
}
