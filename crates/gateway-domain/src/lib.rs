//! Transport-independent gateway primitives.
//!
//! This crate must not depend on protobuf, RPC, persistence, web frameworks, or
//! BTCPay-specific types.

use std::fmt;

/// A secret value whose formatting implementations are always redacted.
///
/// Access is deliberately explicit through [`SecretString::expose_secret`].
#[derive(Default)]
pub struct SecretString(String);

impl SecretString {
    /// Wraps a secret string.
    #[must_use]
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// Borrows the secret value for use at an authenticated boundary.
    #[must_use]
    pub fn expose_secret(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SecretString {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SecretString([REDACTED])")
    }
}

impl fmt::Display for SecretString {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("[REDACTED]")
    }
}

#[cfg(test)]
mod tests {
    use super::SecretString;

    #[test]
    fn display_is_redacted() {
        let secret = SecretString::new("gateway-api-key");
        assert_eq!(secret.to_string(), "[REDACTED]");
        assert!(!secret.to_string().contains(secret.expose_secret()));
    }

    #[test]
    fn debug_is_redacted() {
        let secret = SecretString::new("gateway-api-key");
        let rendered = format!("{secret:?}");
        assert_eq!(rendered, "SecretString([REDACTED])");
        assert!(!rendered.contains(secret.expose_secret()));

        let pretty = format!("{secret:#?}");
        assert!(!pretty.contains(secret.expose_secret()));
    }
}
