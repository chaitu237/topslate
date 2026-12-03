//! An AI agent that works through TopSlate's ten tools.
//!
//! The loop asks a model what to do, runs the tools it asks for through the same code an MCP client
//! uses (the folder guard, the policy, the real command), and gives the answers back, until the model
//! is done or something ends the run. The run always ends in exactly one named way (`Outcome`). A
//! refusal ends it: the model is not asked again, so it cannot try the same thing in other words.
//! The model is never given a way to approve money.

mod anthropic;
mod audit;
mod gemini;
mod model;
mod observer;
mod openai;
mod run;
pub mod testing;

pub use anthropic::AnthropicChat;
pub use audit::{AuditLog, event_json, history_from_log};
pub use gemini::GeminiChat;
pub use model::{ChatModel, Conversation, Message, ModelError, ModelTurn, ToolCall, Usage};
pub use observer::{Event, MemoryObserver, Observer};
pub use openai::OpenAiChat;
pub use run::{Agent, CancelFlag, Limits, Outcome, RunOptions, RunReport, Task};
