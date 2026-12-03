//! The two digests that decide what an edit invalidates.

use serde_json::json;
use sha2::{Digest as _, Sha256};

use crate::document::VideoSpec;

/// A SHA-256 as 64 lowercase hexadecimal characters.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Digest(String);

impl Digest {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    fn of(value: &serde_json::Value) -> Digest {
        // `serde_json` keeps object keys sorted, so the text is canonical.
        let hash = Sha256::digest(value.to_string().as_bytes());
        Digest(hash.iter().map(|byte| format!("{byte:02x}")).collect())
    }
}

impl std::fmt::Display for Digest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl VideoSpec {
    /// Covers what the video is about: title, topic, thesis and recipe.
    /// A change here means the research is out of date.
    pub fn brief_digest(&self) -> Digest {
        Digest::of(&json!({
            "title": self.front.title,
            "topic": self.front.topic,
            "creator_thesis": self.front.creator_thesis,
            "recipe_ref": self.front.recipe_ref,
        }))
    }

    /// Covers what was approved: the scenes, the render settings and the
    /// written body. Schedule, target platforms and the approval record are
    /// deliberately left out.
    pub fn script_digest(&self) -> Digest {
        Digest::of(&json!({
            "scenes": self.front.scenes,
            "render": self.front.render,
            "body": self.body,
        }))
    }
}
