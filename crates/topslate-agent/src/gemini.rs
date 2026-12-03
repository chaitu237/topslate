//! The agent's model, over Gemini's Interactions API with function calling, in the stateless mode
//! (`store: false`): the whole conversation is sent each turn, and the model's own steps (its
//! reasoning included) are sent back exactly as they were received, which Google's page says to do.
//! Written from the page read on 2026-11-14 (`tests/fixtures/gemini/README.md` lists what it does
//! not say). The key, the host and the error rules are `topslate-providers`'.

use std::collections::HashMap;
use std::time::Duration;

use async_trait::async_trait;
use serde_json::{Map, Value, json};
use topslate_core::Micros;
use topslate_mcp::ToolSpec;
use topslate_providers::gemini::Gemini;

use crate::model::{
    ChatModel, Conversation, Message, ModelError, ModelTurn, ToolCall, Usage, from_provider_error,
};

const TURN_TIMEOUT: Duration = Duration::from_secs(300);

pub struct GeminiChat {
    service: Gemini,
}

impl GeminiChat {
    pub fn new(service: Gemini) -> GeminiChat {
        GeminiChat { service }
    }

    fn request(&self, conversation: &Conversation, tools: &[ToolSpec]) -> Value {
        // A tool's answer names the function, which only the call it answers knows.
        let mut names: HashMap<&str, &str> = HashMap::new();
        for message in &conversation.messages {
            if let Message::Assistant { calls, .. } = message {
                for call in calls {
                    names.insert(&call.id, &call.name);
                }
            }
        }
        let mut input: Vec<Value> = Vec::new();
        for message in &conversation.messages {
            match message {
                Message::User(text) => input.push(json!({"type": "user_input", "content": text})),
                // The model's own steps, exactly as received, when it gave them to us.
                Message::Assistant {
                    vendor: Some(Value::Array(steps)),
                    ..
                } => input.extend(steps.iter().cloned()),
                // Written by something else (a script, another model): said in the same terms.
                Message::Assistant { text, calls, .. } => {
                    if !text.is_empty() {
                        input.push(json!({
                            "type": "model_output",
                            "content": [{"type": "text", "text": text}],
                        }));
                    }
                    for call in calls {
                        input.push(json!({
                            "type": "function_call",
                            "id": call.id,
                            "name": call.name,
                            "arguments": call.arguments,
                        }));
                    }
                }
                Message::ToolResult {
                    call_id,
                    text,
                    is_error,
                } => input.push(json!({
                    "type": "function_result",
                    "name": names.get(call_id.as_str()).copied().unwrap_or_default(),
                    "call_id": call_id,
                    "result": [{
                        "type": "text",
                        "text": if *is_error { format!("error: {text}") } else { text.clone() },
                    }],
                })),
            }
        }
        let mut body = json!({
            "model": self.service.text_model_name(),
            "store": false,
            "system_instruction": conversation.system,
            "input": input,
        });
        if !tools.is_empty() {
            body["tools"] = tools
                .iter()
                .map(|tool| {
                    json!({
                        "type": "function",
                        "name": tool.name,
                        "description": tool.description,
                        "parameters": subset(&tool.schema),
                    })
                })
                .collect();
        }
        body
    }
}

/// Only a subset of the OpenAPI schema is supported, so a schema is cut down to what that subset has
/// and nothing that carries meaning for the model is lost (types, names, required, allowed values,
/// bounds). Keys outside it, such as `additionalProperties`, would be refused.
fn subset(schema: &Value) -> Value {
    const KEPT: [&str; 8] = [
        "type",
        "description",
        "required",
        "enum",
        "minimum",
        "maximum",
        "minItems",
        "maxItems",
    ];
    let Some(object) = schema.as_object() else {
        return schema.clone();
    };
    let mut cut = Map::new();
    for (key, value) in object {
        if KEPT.contains(&key.as_str()) {
            cut.insert(key.clone(), value.clone());
        } else if key == "properties" {
            let named = value.as_object().map(|props| {
                props
                    .iter()
                    .map(|(name, sub)| (name.clone(), subset(sub)))
                    .collect::<Map<String, Value>>()
            });
            cut.insert(key.clone(), Value::Object(named.unwrap_or_default()));
        } else if key == "items" {
            cut.insert(key.clone(), subset(value));
        }
    }
    Value::Object(cut)
}

#[async_trait]
impl ChatModel for GeminiChat {
    async fn turn(
        &self,
        conversation: &Conversation,
        tools: &[ToolSpec],
    ) -> Result<ModelTurn, ModelError> {
        let body = self.request(conversation, tools);
        // The function-calling page does not show the `Api-Revision` header, so it is not sent.
        let answer = self
            .service
            .interact_json(&body, false, TURN_TIMEOUT)
            .await
            .map_err(from_provider_error)?;
        let steps = answer["steps"].as_array().cloned().unwrap_or_default();
        let mut text = String::new();
        let mut calls = Vec::new();
        for step in &steps {
            match step["type"].as_str() {
                Some("model_output") => {
                    for block in step["content"].as_array().into_iter().flatten() {
                        if block["type"] == "text" {
                            text.push_str(block["text"].as_str().unwrap_or_default());
                        }
                    }
                }
                Some("function_call") => calls.push(ToolCall {
                    id: step["id"]
                        .as_str()
                        .filter(|id| !id.is_empty())
                        .map_or_else(|| format!("call-{}", calls.len()), str::to_string),
                    name: step["name"].as_str().unwrap_or_default().to_string(),
                    arguments: match &step["arguments"] {
                        Value::Null => json!({}),
                        other => other.clone(),
                    },
                }),
                _ => {}
            }
        }
        // `completed` is the usual status; the page does not say what a function call ends with, so
        // anything is accepted when there is a call to act on.
        let status = answer["status"].as_str();
        if calls.is_empty() && !matches!(status, None | Some("completed")) {
            return Err(ModelError::Failed(format!(
                "the request ended with status `{}`",
                status.unwrap_or_default()
            )));
        }
        if steps.is_empty() {
            return Err(ModelError::Failed("the answer contains no steps".into()));
        }
        let n = |key: &str| answer["usage"][key].as_u64().unwrap_or(0);
        Ok(ModelTurn {
            text,
            calls,
            // Search results and the like are billed as input; thinking as output.
            usage: Usage {
                tokens_in: n("total_input_tokens") + n("total_tool_use_tokens"),
                tokens_out: n("total_output_tokens") + n("total_thought_tokens"),
            },
            vendor: Some(Value::Array(steps)),
        })
    }

    fn cost(&self, usage: &Usage) -> Micros {
        self.service.text_cost(usage.tokens_in, usage.tokens_out)
    }
}
