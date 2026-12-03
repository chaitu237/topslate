//! API keys and tokens.
//!
//! A secret lives in the operating system's keychain and nowhere else. The
//! [`Secret`] type cannot be printed, cloned or serialized, and [`Redactor`]
//! strips secrets out of text before it is logged.

mod keychain;
mod memory;
mod redact;
mod secret;

pub use keychain::KeychainStore;
pub use memory::MemoryStore;
pub use redact::Redactor;
pub use secret::{Secret, SecretError, SecretStore};
