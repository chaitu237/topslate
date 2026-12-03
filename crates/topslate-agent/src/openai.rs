//! The agent's model, over any service that speaks the OpenAI chat protocol with tools: a server on
//! this computer (Ollama and the like) or a cloud service. The address, the key rules and the prices
//! are the ones in `data/providers/openai-compatible.toml`; the HTTP, the host rule and the key
//! handling are `topslate-providers`'. This file only turns a conversation into the protocol's JSON and
//! the answer back, and decides which failures are worth asking again after.

use std::time::Duration;

use async_trait::async_trait;
use serde_json::{Value, json};
use topslate_core::Micros;
use topslate_mcp::ToolSpec;
use topslate_providers::openai::OpenAiCompatible;

use crate::model::{
    ChatModel, Conversation, Message, ModelError, ModelTurn, ToolCall, Usage, from_provider_error,
};

/// A turn can take minutes on a local model.
const TURN_TIMEOUT: Duration = Duration::from_secs(600);

pub struct OpenAiChat {
    service: OpenAiCompatible,
}

impl OpenAiChat {
    pub fn new(service: OpenAiCompatible) -> OpenAiChat {
        OpenAiChat { service }
    }

    fn request(&self, conversation: &Conversation, tools: &[ToolSpec]) -> Value {
        let mut messages = vec![json!({"role": "system", "content": conversation.system})];
        for message in &conversation.messages {
            messages.push(match message {
                Message::User(text) => json!({"role": "user", "content": text}),
                Message::Assistant { text, calls, .. } => {
                    let mut assistant = json!({
                        "role": "assistant",
                        "content": if text.is_empty() { Value::Null } else { json!(text) },
                    });
                    if !calls.is_empty() {
                        assistant["tool_calls"] = calls
                            .iter()
                            .map(|call| {
                                json!({
                                    "id": call.id,
                                    "type": "function",
                                    // The protocol wants the arguments as text.
                                    "function": {"name": call.name, "arguments": call.arguments.to_string()},
                                })
                            })
                            .collect();
                    }
                    assistant
                }
                Message::ToolResult {
                    call_id,
                    text,
                    is_error,
                } => json!({
                    "role": "tool",
                    "tool_call_id": call_id,
                    "content": if *is_error { format!("error: {text}") } else { text.clone() },
                }),
            });
        }
        let mut body = json!({
            "model": self.service.model_name(),
            "messages": messages,
            "stream": false,
        });
        // Some servers refuse an empty list of tools, so none is sent when there are none.
        if !tools.is_empty() {
            body["tools"] = tools
                .iter()
                .map(|tool| {
                    json!({
                        "type": "function",
                        "function": {
                            "name": tool.name,
                            "description": tool.description,
                            "parameters": tool.schema,
                        },
                    })
                })
                .collect();
        }
        body
    }
}

/// One tool call as the service wrote it. Arguments that are not JSON are kept as the text they
/// were, so the loop sees a mistake rather than a guess.
fn call_from(index: usize, raw: &Value) -> ToolCall {
    let function = &raw["function"];
    let arguments = match &function["arguments"] {
        Value::String(text) => {
            serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.clone()))
        }
        Value::Null => json!({}),
        other => other.clone(),
    };
    ToolCall {
        id: raw["id"]
            .as_str()
            .filter(|id| !id.is_empty())
            .map_or_else(|| format!("call-{index}"), str::to_string),
        name: function["name"].as_str().unwrap_or_default().to_string(),
        arguments,
    }
}

#[async_trait]
impl ChatModel for OpenAiChat {
    async fn turn(
        &self,
        conversation: &Conversation,
        tools: &[ToolSpec],
    ) -> Result<ModelTurn, ModelError> {
        let body = self.request(conversation, tools);
        let answer = self
            .service
            .chat_json(&body, TURN_TIMEOUT)
            .await
            .map_err(from_provider_error)?;
        let choice = answer["choices"]
            .as_array()
            .and_then(|c| c.first())
            .ok_or_else(|| ModelError::Failed("the service gave no answer".into()))?;
        if let Some(refusal) = choice["message"]["refusal"]
            .as_str()
            .filter(|r| !r.is_empty())
        {
            return Err(ModelError::Failed(refusal.to_string()));
        }
        if choice["finish_reason"].as_str() == Some("length") {
            return Err(ModelError::Failed(
                "the answer was cut off because it reached the model's length limit".into(),
            ));
        }
        let calls: Vec<ToolCall> = choice["message"]["tool_calls"]
            .as_array()
            .map(|list| {
                list.iter()
                    .enumerate()
                    .map(|(i, c)| call_from(i, c))
                    .collect()
            })
            .unwrap_or_default();
        let tokens = |key: &str| answer["usage"][key].as_u64().unwrap_or(0);
        Ok(ModelTurn {
            text: choice["message"]["content"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
            calls,
            usage: Usage {
                tokens_in: tokens("prompt_tokens"),
                tokens_out: tokens("completion_tokens"),
            },
            vendor: None,
        })
    }

    fn cost(&self, usage: &Usage) -> Micros {
        self.service.cost_of(usage.tokens_in, usage.tokens_out)
    }
}
