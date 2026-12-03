//! A model that follows a script, for tests: no network, no cost unless the script says so.

use std::sync::Mutex;

use async_trait::async_trait;
use serde_json::Value;
use topslate_core::Micros;
use topslate_mcp::ToolSpec;

use crate::model::{ChatModel, Conversation, ModelError, ModelTurn, ToolCall, Usage};

/// One answer the script gives.
#[derive(Clone, Debug)]
pub enum Step {
    /// Says this and asks for nothing: the model is done.
    Say(String),
    /// Asks for one tool.
    Call(&'static str, Value),
    /// Asks for several tools at once.
    Calls(Vec<(&'static str, Value)>),
    Fail(ModelError),
}

pub struct ScriptedModel {
    steps: Mutex<std::collections::VecDeque<Step>>,
    seen: Mutex<Vec<(Conversation, Vec<ToolSpec>)>>,
    cost_per_turn: Micros,
}

impl ScriptedModel {
    pub fn new(steps: Vec<Step>) -> ScriptedModel {
        ScriptedModel {
            steps: Mutex::new(steps.into()),
            seen: Mutex::new(Vec::new()),
            cost_per_turn: Micros::ZERO,
        }
    }

    /// Every turn costs this much.
    pub fn costing(mut self, per_turn: Micros) -> ScriptedModel {
        self.cost_per_turn = per_turn;
        self
    }

    /// How many times the model was asked.
    pub fn turns_asked(&self) -> usize {
        self.seen.lock().unwrap().len()
    }

    /// Steps of the script nobody asked for.
    pub fn unused(&self) -> usize {
        self.steps.lock().unwrap().len()
    }

    /// What the model was shown on each turn.
    pub fn seen(&self) -> Vec<(Conversation, Vec<ToolSpec>)> {
        self.seen.lock().unwrap().clone()
    }
}

#[async_trait]
impl ChatModel for ScriptedModel {
    async fn turn(
        &self,
        conversation: &Conversation,
        tools: &[ToolSpec],
    ) -> Result<ModelTurn, ModelError> {
        let turn = self.seen.lock().unwrap().len();
        self.seen
            .lock()
            .unwrap()
            .push((conversation.clone(), tools.to_vec()));
        let step = self
            .steps
            .lock()
            .unwrap()
            .pop_front()
            .ok_or_else(|| ModelError::Failed("the script has no more turns".into()))?;
        let call = |n: usize, name: &str, arguments: Value| ToolCall {
            id: format!("call-{turn}-{n}"),
            name: name.to_string(),
            arguments,
        };
        let (text, calls) = match step {
            Step::Say(text) => (text, Vec::new()),
            Step::Call(name, arguments) => (String::new(), vec![call(0, name, arguments)]),
            Step::Calls(list) => (
                String::new(),
                list.into_iter()
                    .enumerate()
                    .map(|(n, (name, arguments))| call(n, name, arguments))
                    .collect(),
            ),
            Step::Fail(error) => return Err(error),
        };
        Ok(ModelTurn {
            text,
            calls,
            usage: Usage {
                tokens_in: 100,
                tokens_out: 20,
            },
            vendor: None,
        })
    }

    fn cost(&self, _usage: &Usage) -> Micros {
        self.cost_per_turn
    }
}
