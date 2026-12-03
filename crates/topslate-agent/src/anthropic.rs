//! The agent's model, over Anthropic's Messages API with tool use. Written from the documentation
//! read on 2026-11-14 (`docs/provider-notes/anthropic.md`). The assistant's own content blocks, its
//! thinking blocks included, are sent back exactly as received, which the API requires; the answers
//! to one turn's tool calls travel in ONE user message with the `tool_result` blocks first. The key,
//! the host and the error rules are `topslate-providers`'.

use std::time::Duration;

use async_trait::async_trait;
use serde_json::{Value, json};
use topslate_core::Micros;
use topslate_mcp::ToolSpec;
use topslate_providers::anthropic::Anthropic;

use crate::model::{
    ChatModel, Conversation, Message, ModelError, ModelTurn, ToolCall, Usage, from_provider_error,
};

const TURN_TIMEOUT: Duration = Duration::from_secs(600);

pub struct AnthropicChat {
    service: Anthropic,
}

impl AnthropicChat {
    pub fn new(service: Anthropic) -> AnthropicChat {
        AnthropicChat { service }
    }

    fn request(&self, conversation: &Conversation, tools: &[ToolSpec]) -> Value {
        let mut messages: Vec<Value> = Vec::new();
        // Answers to tool calls are gathered, then written as one user message.
        let mut answers: Vec<Value> = Vec::new();
        let flush = |messages: &mut Vec<Value>, answers: &mut Vec<Value>| {
            if !answers.is_empty() {
                messages.push(json!({"role": "user", "content": std::mem::take(answers)}));
            }
        };
        for message in &conversation.messages {
            match message {
                Message::ToolResult {
                    call_id,
                    text,
                    is_error,
                } => {
                    let mut block = json!({
                        "type": "tool_result",
                        "tool_use_id": call_id,
                        "content": text,
                    });
                    if *is_error {
                        block["is_error"] = json!(true);
                    }
                    answers.push(block);
                }
                Message::User(text) => {
                    flush(&mut messages, &mut answers);
                    messages.push(json!({"role": "user", "content": text}));
                }
                Message::Assistant {
                    vendor: Some(Value::Array(blocks)),
                    ..
                } => {
                    flush(&mut messages, &mut answers);
                    messages.push(json!({"role": "assistant", "content": blocks}));
                }
                Message::Assistant { text, calls, .. } => {
                    flush(&mut messages, &mut answers);
                    let mut blocks = Vec::new();
                    if !text.is_empty() {
                        blocks.push(json!({"type": "text", "text": text}));
                    }
                    for call in calls {
                        blocks.push(json!({
                            "type": "tool_use",
                            "id": call.id,
                            "name": call.name,
                            "input": call.arguments,
                        }));
                    }
                    messages.push(json!({"role": "assistant", "content": blocks}));
                }
            }
        }
        flush(&mut messages, &mut answers);
        let mut body = json!({
            "model": self.service.model_name(),
            "max_tokens": self.service.max_tokens(),
            "stream": false,
            "system": conversation.system,
            "messages": messages,
        });
        if !tools.is_empty() {
            body["tools"] = tools
                .iter()
                .map(|tool| {
                    json!({
                        "name": tool.name,
                        "description": tool.description,
                        "input_schema": tool.schema,
                    })
                })
                .collect();
        }
        body
    }
}

#[async_trait]
impl ChatModel for AnthropicChat {
    async fn turn(
        &self,
        conversation: &Conversation,
        tools: &[ToolSpec],
    ) -> Result<ModelTurn, ModelError> {
        let body = self.request(conversation, tools);
        let answer = self
            .service
            .messages_json(&body, TURN_TIMEOUT)
            .await
            .map_err(from_provider_error)?;
        match answer["stop_reason"].as_str() {
            Some("max_tokens") => {
                return Err(ModelError::Failed(
                    "the answer was cut off because it reached the length limit".into(),
                ));
            }
            Some("refusal") => {
                let why = answer["stop_details"]["explanation"]
                    .as_str()
                    .unwrap_or("the model declined the request");
                return Err(ModelError::Failed(why.to_string()));
            }
            Some("pause_turn") => {
                return Err(ModelError::Failed(
                    "the model paused a long turn, which this program does not continue yet".into(),
                ));
            }
            _ => {}
        }
        let blocks = answer["content"]
            .as_array()
            .ok_or_else(|| ModelError::Failed("the answer contains no content".into()))?;
        let mut text = String::new();
        let mut calls = Vec::new();
        for block in blocks {
            match block["type"].as_str() {
                Some("text") => text.push_str(block["text"].as_str().unwrap_or_default()),
                Some("tool_use") => calls.push(ToolCall {
                    id: block["id"]
                        .as_str()
                        .filter(|id| !id.is_empty())
                        .map_or_else(|| format!("call-{}", calls.len()), str::to_string),
                    name: block["name"].as_str().unwrap_or_default().to_string(),
                    arguments: match &block["input"] {
                        Value::Null => json!({}),
                        other => other.clone(),
                    },
                }),
                _ => {}
            }
        }
        let n = |key: &str| answer["usage"][key].as_u64().unwrap_or(0);
        Ok(ModelTurn {
            text,
            calls,
            usage: Usage {
                tokens_in: n("input_tokens"),
                tokens_out: n("output_tokens"),
            },
            vendor: Some(Value::Array(blocks.clone())),
        })
    }

    fn cost(&self, usage: &Usage) -> Micros {
        self.service.cost_of(usage.tokens_in, usage.tokens_out)
    }
}
