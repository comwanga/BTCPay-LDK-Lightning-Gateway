//! Typed gateway configuration with safety-first defaults.

use serde::Deserialize;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use thiserror::Error;

const DEFAULT_LISTEN_ADDRESS: SocketAddr =
    SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 8088));

/// Top-level Phase 1 configuration.
#[derive(Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct GatewayConfig {
    /// Bitcoin network selected for this process.
    #[serde(default)]
    pub network: BitcoinNetwork,
    /// Gateway API listener configuration.
    #[serde(default)]
    pub api: ApiConfig,
}

impl GatewayConfig {
    /// Parses TOML and applies semantic validation.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError`] when TOML parsing fails, an unknown field is
    /// present, or a safety invariant is violated.
    pub fn from_toml(input: &str) -> Result<Self, ConfigError> {
        let config: Self = toml::from_str(input)?;
        config.validate()?;
        Ok(config)
    }

    /// Validates Phase 1 safety invariants.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError`] for a zero port, non-loopback listener, or
    /// mainnet selection.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.api.listen_address.port() == 0 {
            return Err(ConfigError::ZeroListenPort);
        }
        if !self.api.listen_address.ip().is_loopback() {
            return Err(ConfigError::NonLoopbackListenDisabled);
        }
        if self.network == BitcoinNetwork::Mainnet {
            return Err(ConfigError::MainnetDisabled);
        }
        Ok(())
    }
}

/// Supported Bitcoin networks.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum BitcoinNetwork {
    /// Local deterministic development network.
    #[default]
    Regtest,
    /// Public experimental network.
    Signet,
    /// Public test network.
    Testnet,
    /// Bitcoin mainnet; rejected throughout Phase 1.
    Mainnet,
}

/// Gateway API listener settings.
#[derive(Debug, Deserialize, Eq, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct ApiConfig {
    /// `host:port` on which a future API may listen.
    pub listen_address: SocketAddr,
}

impl Default for ApiConfig {
    fn default() -> Self {
        Self {
            listen_address: DEFAULT_LISTEN_ADDRESS,
        }
    }
}

/// Configuration parsing or safety validation failure.
#[derive(Debug, Error)]
pub enum ConfigError {
    /// TOML syntax, type, or unknown-field error.
    #[error("invalid configuration: {0}")]
    Toml(#[from] toml::de::Error),
    /// Port zero cannot accept gateway requests.
    #[error("api.listen_address port must not be zero")]
    ZeroListenPort,
    /// Non-loopback control-plane binding is not available in Phase 1.
    #[error("non-loopback api.listen_address is disabled until authentication is implemented")]
    NonLoopbackListenDisabled,
    /// The complete mainnet guard does not exist yet.
    #[error("mainnet is disabled in this experimental phase")]
    MainnetDisabled,
}

#[cfg(test)]
mod tests {
    use super::{BitcoinNetwork, ConfigError, GatewayConfig};

    #[test]
    fn empty_input_uses_regtest_and_loopback() {
        let result = GatewayConfig::from_toml("");
        assert!(result.is_ok());
        if let Ok(config) = result {
            assert_eq!(config.network, BitcoinNetwork::Regtest);
            assert_eq!(config.api.listen_address.to_string(), "127.0.0.1:8088");
        }
    }

    #[test]
    fn rejects_unknown_fields() {
        let result = GatewayConfig::from_toml("surprise = true");
        assert!(matches!(result, Err(ConfigError::Toml(_))));
    }

    #[test]
    fn rejects_malformed_socket_address() {
        let result = GatewayConfig::from_toml("[api]\nlisten_address = 'localhost'");
        assert!(matches!(result, Err(ConfigError::Toml(_))));
    }

    #[test]
    fn rejects_duplicate_keys() {
        let result = GatewayConfig::from_toml("network = 'regtest'\nnetwork = 'signet'");
        assert!(matches!(result, Err(ConfigError::Toml(_))));
    }

    #[test]
    fn rejects_non_loopback_listener() {
        let result = GatewayConfig::from_toml("[api]\nlisten_address = '0.0.0.0:8088'");
        assert!(matches!(
            result,
            Err(ConfigError::NonLoopbackListenDisabled)
        ));
    }

    #[test]
    fn rejects_mainnet() {
        let result = GatewayConfig::from_toml("network = 'mainnet'");
        assert!(matches!(result, Err(ConfigError::MainnetDisabled)));
    }
}
