//! Every slow or paid action as a durable job.
//!
//! A job is one provider call or one export. Before it runs, a finished job
//! asking for exactly the same thing is looked for and reused at no cost;
//! this is also how an interrupted run picks up where it stopped. Then the
//! spend caps are checked, so money is never spent past a cap without the
//! person saying so. Network failures and "slow down" answers are retried
//! with waits; refusals and bad requests are not. Every step is written to
//! the job's log, with secrets removed.

mod gate;
mod ledger;
mod runner;

use std::collections::HashMap;
use std::time::Duration;

use futures::future::BoxFuture;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use topslate_core::Micros;
use topslate_providers::{CallRecord, Estimate};
use topslate_store::StoreError;

pub use ledger::{DayLedger, FileLedger, MemoryLedger, civil_date, utc_date};
pub use runner::Runner;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobKind {
    Image,
    Speech,
    Transcribe,
    Music,
    Research,
    Storyboard,
    /// Choosing moments from a transcript.
    Highlights,
    Export,
    /// The slow kinds, made at a provider over minutes (E12b).
    Video,
    ImageEdit,
    Lipsync,
    Upscale,
}

impl JobKind {
    pub fn as_str(self) -> &'static str {
        match self {
            JobKind::Image => "image",
            JobKind::Speech => "speech",
            JobKind::Transcribe => "transcribe",
            JobKind::Music => "music",
            JobKind::Research => "research",
            JobKind::Storyboard => "storyboard",
            JobKind::Highlights => "highlights",
            JobKind::Export => "export",
            JobKind::Video => "video",
            JobKind::ImageEdit => "image_edit",
            JobKind::Lipsync => "lipsync",
            JobKind::Upscale => "upscale",
        }
    }
}

/// What a job asks for.
#[derive(Clone, Debug, PartialEq)]
pub struct JobSpec {
    pub kind: JobKind,
    pub provider: String,
    pub model: String,
    pub prompt_version: String,
    pub request: serde_json::Value,
    pub estimate: Estimate,
}

/// The same request to the same provider and model with the same prompt
/// gives the same key, whatever order its fields were written in. The
/// provider is part of it: two providers can offer a model of the same name.
pub fn idempotency_key(spec: &JobSpec) -> String {
    // serde_json keeps object keys sorted, so this text is canonical.
    let canonical = serde_json::json!({
        "kind": spec.kind.as_str(),
        "provider": spec.provider,
        "model": spec.model,
        "prompt_version": spec.prompt_version,
        "request": spec.request,
    })
    .to_string();
    Sha256::digest(canonical.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The spend limits. A job that would take spending past either stops and asks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Caps {
    pub project: Micros,
    pub day: Micros,
}

impl Default for Caps {
    fn default() -> Caps {
        Caps {
            project: Micros(2_000_000),
            day: Micros(5_000_000),
        }
    }
}

/// How calls to a provider's models are spread out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Schedule {
    /// The most calls to one model that may run at once.
    pub at_once: usize,
    /// How many calls a minute each model allows, by model name. A model that
    /// is not listed, or is listed as 0, is not spaced out.
    pub per_minute: HashMap<String, u32>,
}

impl Schedule {
    /// Up to `at_once` calls to a model together, with no spacing.
    pub fn at_most(at_once: usize) -> Schedule {
        Schedule {
            at_once,
            per_minute: HashMap::new(),
        }
    }
}

/// Waiting between retries. Tests replace it so they do not sleep.
pub trait Pause: Send + Sync {
    fn wait(&self, duration: Duration) -> BoxFuture<'_, ()>;
}

/// Really waits.
pub struct TokioPause;

impl Pause for TokioPause {
    fn wait(&self, duration: Duration) -> BoxFuture<'_, ()> {
        Box::pin(tokio::time::sleep(duration))
    }
}

/// How retries are spaced.
#[derive(Clone, Debug)]
pub struct Retry {
    pub attempts: u32,
    pub waits: [Duration; 3],
    /// The longest wait a provider's "try again after" is allowed to ask for.
    pub longest: Duration,
}

impl Default for Retry {
    fn default() -> Retry {
        Retry {
            attempts: 4,
            waits: [
                Duration::from_secs(1),
                Duration::from_secs(4),
                Duration::from_secs(16),
            ],
            longest: Duration::from_secs(60),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum JobEvent {
    Queued {
        id: String,
        kind: JobKind,
    },
    Started {
        id: String,
    },
    Retrying {
        id: String,
        attempt: u32,
        wait_ms: u64,
    },
    Reused {
        id: String,
    },
    Succeeded {
        id: String,
        cost: Micros,
    },
    NeedsApproval {
        id: String,
        estimate: Micros,
        committed: Micros,
        cap: Micros,
        which: &'static str,
    },
    Failed {
        id: String,
        reason: String,
    },
    Cancelled {
        id: String,
    },
}

/// What a piece of work hands back.
pub struct Done {
    pub result: serde_json::Value,
    pub record: Option<CallRecord>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    pub id: String,
    pub result: serde_json::Value,
    /// What this run spent; zero when an earlier result was reused.
    pub cost: Micros,
    pub reused: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum JobError {
    #[error(
        "this would spend {estimate} with {committed} already spent; the {which} limit is {cap}"
    )]
    NeedsApproval {
        estimate: Micros,
        committed: Micros,
        cap: Micros,
        which: &'static str,
    },
    #[error("{0}")]
    Failed(String),
    #[error("cancelled")]
    Cancelled,
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("the spending record could not be used: {0}")]
    Ledger(String),
}
