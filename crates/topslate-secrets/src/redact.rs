//! Stripping secrets out of text.

use std::sync::LazyLock;

use regex::Regex;

use crate::secret::Secret;

const MASK: &str = "[redacted]";
/// Shorter values would turn ordinary words into `[redacted]`.
const MIN_REGISTERED_LEN: usize = 8;

/// Shapes that are secrets wherever they appear, even if never registered.
static KNOWN_SHAPES: LazyLock<[Regex; 4]> = LazyLock::new(|| {
    [
        // Google API keys.
        Regex::new(r"AIza[0-9A-Za-z_-]{35}").expect("valid pattern"),
        // Google's newer API key shape: `AQ.` and a long run of key characters.
        Regex::new(r"AQ\.[0-9A-Za-z_-]{30,}").expect("valid pattern"),
        // `sk-` style provider keys.
        Regex::new(r"sk-[A-Za-z0-9_-]{20,}").expect("valid pattern"),
        // Bearer tokens.
        Regex::new(r"Bearer [A-Za-z0-9._~+/=-]{16,}").expect("valid pattern"),
    ]
});

/// The value of an `x-goog-api-key` header, whatever it looks like.
static API_KEY_HEADER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(x-goog-api-key:\s*)\S+").expect("valid pattern"));

/// Removes secrets from text that is about to be logged or shown.
#[derive(Clone, Default)]
pub struct Redactor {
    registered: Vec<String>,
}

impl Redactor {
    /// Remembers a value so it is removed wherever it appears. Values
    /// shorter than eight characters are ignored.
    pub fn register(&mut self, secret: &Secret) {
        let value = secret.expose();
        if value.len() >= MIN_REGISTERED_LEN && !self.registered.iter().any(|v| v == value) {
            self.registered.push(value.to_string());
            // Longest first, so a secret that contains another is removed whole.
            self.registered.sort_by_key(|v| std::cmp::Reverse(v.len()));
        }
    }

    pub fn redact(&self, text: &str) -> String {
        let mut out = text.to_string();
        for value in &self.registered {
            if out.contains(value.as_str()) {
                out = out.replace(value.as_str(), MASK);
            }
        }
        for shape in KNOWN_SHAPES.iter() {
            if shape.is_match(&out) {
                out = shape.replace_all(&out, MASK).into_owned();
            }
        }
        if API_KEY_HEADER.is_match(&out) {
            out = API_KEY_HEADER
                .replace_all(&out, format!("${{1}}{MASK}"))
                .into_owned();
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secret::Secret;

    #[test]
    fn redactor_removes_registered_values_and_known_shapes() {
        let mut r = Redactor::default();
        r.register(&Secret::new("my-private-token-xyz".into()));
        r.register(&Secret::new("short".into()));
        let line = "GET ?k=my-private-token-xyz key AIzaSyA1234567890abcdefghijklmnopqrstuvw x-goog-api-key: abc123 short";
        let out = r.redact(line);
        assert!(!out.contains("my-private-token-xyz"));
        assert!(!out.contains("AIzaSyA1234567890"));
        assert!(!out.contains("abc123"));
        assert!(out.contains("short"));
        assert_eq!(r.redact("nothing secret here"), "nothing secret here");
    }

    #[test]
    fn redactor_catches_bearer_tokens_and_provider_keys_it_was_never_told_about() {
        let r = Redactor::default();
        let out = r.redact(
            "Authorization: Bearer abcDEF123456._~+/=xyz\nkey=sk-proj_ABCDEFGHIJKLMNOPQRSTUV\nX-Goog-Api-Key:   zzz999",
        );
        assert!(!out.contains("abcDEF123456"));
        assert!(!out.contains("ABCDEFGHIJKLMNOP"));
        assert!(!out.contains("zzz999"));
        assert_eq!(out.matches("[redacted]").count(), 3);
    }

    #[test]
    fn the_newer_google_key_shape_is_caught_without_being_registered() {
        // Not a real key: the right shape only.
        let text = "key AQ.Ab8Rn0Tq-fake_shape_0123456789abcdefghij was sent";
        let shown = Redactor::default().redact(text);
        assert_eq!(shown, "key [redacted] was sent");
        assert_eq!(
            Redactor::default().redact("AQ.short and AQUA.sea"),
            "AQ.short and AQUA.sea"
        );
    }

    #[test]
    fn a_registered_value_with_regex_characters_is_matched_literally() {
        let mut r = Redactor::default();
        r.register(&Secret::new("a.b*c(d)e+f?".into()));
        assert_eq!(
            r.redact("x a.b*c(d)e+f? y aXb*c(d)e+f? z"),
            "x [redacted] y aXb*c(d)e+f? z"
        );
    }
}
