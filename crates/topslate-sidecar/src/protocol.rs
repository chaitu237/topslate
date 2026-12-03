//! What is said in each direction. Version 1.

use serde::{Deserialize, Serialize};

/// The version this program speaks. A sidecar that answers with another is refused.
pub const PROTOCOL_VERSION: u32 = 1;

/// What a sidecar does. One sidecar does one thing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Text in, a recording out.
    Speech,
    /// A recording in, the words and when each is said out.
    Transcribe,
}

/// The model file a sidecar needs, so the studio can check it against the model registry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelFile {
    pub file: String,
    pub sha256: String,
}

/// What a sidecar says about itself when it starts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hello {
    pub name: String,
    pub protocol: u32,
    pub kind: Kind,
    /// Language codes it handles (`hi`, `mr`, `en`); empty means it does not say.
    pub languages: Vec<String>,
    pub model: Option<ModelFile>,
    /// The most memory it will use, in megabytes.
    pub peak_memory_mb: u64,
    /// How long it takes for one minute of audio, in seconds, on this machine.
    pub seconds_per_audio_minute: f64,
    /// What one minute of audio costs, in millionths of a dollar. A local model costs 0.
    pub cost_micros_per_audio_minute: i64,
}

/// One word and when it is said, in milliseconds from the start of the recording.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Word {
    pub text: String,
    pub start_ms: u64,
    pub end_ms: u64,
}
