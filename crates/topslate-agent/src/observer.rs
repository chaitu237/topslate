use serde_json::Value;
use topslate_core::Micros;

use crate::run::Outcome;

/// Everything the loop does, in order, for a log or a test.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Started {
        task: String,
        level: u8,
        /// The version of the system prompt the model was given.
        prompt_version: String,
    },
    Model {
        step: u32,
        text: String,
        calls: usize,
        tokens_in: u64,
        tokens_out: u64,
        cost: Micros,
    },
    ToolCalled {
        step: u32,
        id: String,
        name: String,
        arguments: Value,
    },
    /// How a call ended: `done`, `failed`, `needs_approval`, `refused` or `mistake`. `rule` is the
    /// policy's or the guard's name for a refusal.
    ToolEnded {
        step: u32,
        id: String,
        kind: &'static str,
        rule: Option<String>,
        text: String,
    },
    Ended {
        outcome: Outcome,
        steps: u32,
        model_cost: Micros,
    },
}

pub trait Observer: Send {
    fn event(&mut self, event: Event);

    /// Whether the record of the run is being kept. The loop does not act, or go on, while it is not:
    /// a run that cannot be recorded stops.
    fn healthy(&self) -> bool {
        true
    }
}

/// Keeps every event in memory.
#[derive(Default)]
pub struct MemoryObserver {
    pub events: Vec<Event>,
}

impl Observer for MemoryObserver {
    fn event(&mut self, event: Event) {
        self.events.push(event);
    }
}
