//! The secret value and the interface every secret store offers.

use std::fmt;

/// A key or token. It can be read only by calling [`Secret::expose`], which
/// makes every use easy to find. It cannot be cloned or serialized, and
/// printing it shows `[redacted]`.
pub struct Secret(String);

impl Secret {
    pub fn new(value: String) -> Secret {
        Secret(value)
    }

    /// The actual value. Pass it straight to where it is needed; never log it.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[redacted]")
    }
}

impl fmt::Display for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[redacted]")
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SecretError {
    #[error("the secret store is not available: {0}")]
    Unavailable(String),
    #[error("access to the secret store was refused: {0}")]
    Denied(String),
}

/// Somewhere secrets are kept, addressed by a short name such as `gemini`.
pub trait SecretStore: Send + Sync {
    fn get(&self, name: &str) -> Result<Option<Secret>, SecretError>;
    fn set(&self, name: &str, value: Secret) -> Result<(), SecretError>;
    /// Removing a secret that is not there is not an error.
    fn delete(&self, name: &str) -> Result<(), SecretError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secret_never_prints() {
        let s = Secret::new("AIzaSyA-very-secret-value-0123456789abcd".into());
        assert_eq!(format!("{s:?}"), "[redacted]");
        assert_eq!(format!("{s}"), "[redacted]");
        assert_eq!(s.expose().len(), 40);
    }

    #[test]
    fn secret_inside_another_value_stays_hidden() {
        #[derive(Debug)]
        #[allow(dead_code)]
        struct Request {
            url: &'static str,
            key: Secret,
        }
        let shown = format!(
            "{:?}",
            Request {
                url: "https://x",
                key: Secret::new("hunter2-hunter2".into())
            }
        );
        assert!(!shown.contains("hunter2"));
        assert!(shown.contains("[redacted]"));
    }
}
