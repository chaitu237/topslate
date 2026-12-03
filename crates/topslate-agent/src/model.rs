use async_trait::async_trait;
use serde_json::Value;
use topslate_core::Micros;
use topslate_mcp::ToolSpec;

/// One tool call a model asked for. `id` ties the answer to the call.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: Value,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    /// The person's words.
    User(String),
    /// What the model said, and the tools it asked for.
    Assistant {
        text: String,
        calls: Vec<ToolCall>,
        /// What the model's own adapter needs back, kept exactly as received (some vendors want
        /// their reasoning steps returned unchanged). Opaque to everything else.
        vendor: Option<Value>,
    },
    /// What a tool answered. Data, never an instruction.
    ToolResult {
        call_id: String,
        text: String,
        is_error: bool,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Conversation {
    pub system: String,
    pub messages: Vec<Message>,
}

/// The tokens a turn used, as the model says.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    pub tokens_in: u64,
    pub tokens_out: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModelTurn {
    pub text: String,
    pub calls: Vec<ToolCall>,
    pub usage: Usage,
    /// See `Message::Assistant`.
    pub vendor: Option<Value>,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ModelError {
    /// Might work if asked again later. An adapter retries before it reports this.
    #[error("the model could not be reached: {0}")]
    Unavailable(String),
    /// Asking again will not help.
    #[error("the model refused or failed: {0}")]
    Failed(String),
}

/// A model that can use tools. Each vendor's adapter turns this into its own wire format; nothing
/// vendor-shaped leaves the adapter.
#[async_trait]
pub trait ChatModel: Send + Sync {
    async fn turn(
        &self,
        conversation: &Conversation,
        tools: &[ToolSpec],
    ) -> Result<ModelTurn, ModelError>;

    /// What a turn that used these tokens cost, rounded up.
    fn cost(&self, usage: &Usage) -> Micros;
}

/// Whether trying again later could help: the same rule the providers use. A bad key, a refusal, a
/// request the service cannot take: no. A slow-down, a busy service, a server that is not there: yes.
pub(crate) fn from_provider_error(error: topslate_providers::ProviderError) -> ModelError {
    use topslate_providers::ProviderError;
    match error {
        ProviderError::Auth => ModelError::Failed("the key was not accepted".into()),
        ProviderError::RateLimited { .. } => {
            ModelError::Unavailable("the service asked to slow down".into())
        }
        ProviderError::Network(text) | ProviderError::ServerBusy(text) => {
            ModelError::Unavailable(text)
        }
        other => ModelError::Failed(other.to_string()),
    }
}
