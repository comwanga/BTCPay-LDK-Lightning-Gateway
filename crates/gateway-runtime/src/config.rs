//! Typed gateway configuration with safety-first defaults.

use serde::Deserialize;
use std::{
    net::{Ipv4Addr, SocketAddr, SocketAddrV4},
    path::PathBuf,
};
use thiserror::Error;

const DEFAULT_LISTEN_ADDRESS: SocketAddr =
    SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 8088));

/// Top-level gateway configuration.
#[derive(Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct GatewayConfig {
    /// Bitcoin network selected for this process.
    #[serde(default)]
    pub network: BitcoinNetwork,
    /// Gateway API listener configuration.
    #[serde(default)]
    pub api: ApiConfig,
    /// Authenticated LDK Server connection used by read-only diagnostics.
    pub ldk: Option<LdkBackendConfig>,
}

/// File-backed LDK Server credentials and transport settings.
///
/// Secret values are deliberately not accepted inline, keeping them out of
/// configuration diagnostics and serialized command arguments.
#[derive(Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct LdkBackendConfig {
    /// HTTPS endpoint containing only a scheme and authority.
    pub endpoint: String,
    /// PEM certificate file used to pin the LDK Server identity.
    pub server_certificate_file: PathBuf,
    /// File containing the shared HMAC key.
    pub api_key_file: PathBuf,
    /// Per-request timeout in milliseconds.
    #[serde(default = "default_request_timeout_ms")]
    pub request_timeout_ms: u64,
}

const fn default_request_timeout_ms() -> u64 {
    5_000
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
        if let Some(ldk) = &self.ldk {
            if parse_https_authority(&ldk.endpoint).is_none() {
                return Err(ConfigError::InvalidLdkEndpoint);
            }
            if ldk.request_timeout_ms == 0 || ldk.request_timeout_ms > 120_000 {
                return Err(ConfigError::InvalidLdkTimeout);
            }
            if ldk.server_certificate_file.as_os_str().is_empty()
                || ldk.api_key_file.as_os_str().is_empty()
            {
                return Err(ConfigError::MissingLdkCredentialFile);
            }
        }
        Ok(())
    }
}

fn parse_https_authority(endpoint: &str) -> Option<http::uri::Authority> {
    let uri = endpoint.parse::<http::Uri>().ok()?;
    if uri.scheme_str() != Some("https") || uri.path_and_query()?.as_str() != "/" {
        return None;
    }
    let authority = uri.authority()?;
    let has_port = authority.as_str().strip_prefix('[').map_or_else(
        || authority.as_str().contains(':'),
        |value| value.contains("]:"),
    );
    if authority.as_str().len() > 255
        || authority.host().is_empty()
        || authority.as_str().contains('@')
        || (has_port && authority.port_u16().is_none())
    {
        return None;
    }
    Some(authority.clone())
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
    /// Bitcoin mainnet; rejected throughout the experimental phases.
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
    #[error("invalid configuration")]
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
    /// LDK endpoint is not a bare HTTPS authority.
    #[error("ldk.endpoint must contain only an HTTPS authority")]
    InvalidLdkEndpoint,
    /// LDK timeout is outside the adapter's accepted range.
    #[error("ldk.request_timeout_ms must be between 1 and 120000")]
    InvalidLdkTimeout,
    /// A credential file path is empty.
    #[error("LDK certificate and API key file paths must not be empty")]
    MissingLdkCredentialFile,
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
            assert!(config.ldk.is_none());
        }
    }

    #[test]
    fn parses_file_backed_ldk_credentials() {
        let input = "[ldk]\nendpoint = 'https://127.0.0.1:3536'\nserver_certificate_file = 'server.pem'\napi_key_file = 'api-key'";
        let result = GatewayConfig::from_toml(input);
        assert!(result.is_ok());
        if let Ok(config) = result {
            assert_eq!(config.ldk.map(|ldk| ldk.request_timeout_ms), Some(5_000));
        }
    }

    #[test]
    fn rejects_invalid_ldk_endpoint_authorities() {
        for endpoint in [
            "https://secret@127.0.0.1:3536",
            "https://127.0.0.1:3536?secret=value",
            "https://",
            "https://:3536",
            "https://127.0.0.1:not-a-port",
            "https://127.0.0.1:65536",
            "https://127.0.0.1:3536/path",
            "http://127.0.0.1:3536",
        ] {
            let input = format!(
                "[ldk]\nendpoint = '{endpoint}'\nserver_certificate_file = 'server.pem'\napi_key_file = 'api-key'"
            );
            assert!(
                matches!(
                    GatewayConfig::from_toml(&input),
                    Err(ConfigError::InvalidLdkEndpoint)
                ),
                "{endpoint}"
            );
        }
    }

    #[test]
    fn accepts_dns_ipv4_and_ipv6_https_authorities() {
        for endpoint in [
            "https://localhost",
            "https://ldk.example:3536",
            "https://127.0.0.1:3536",
            "https://[::1]:3536",
        ] {
            let input = format!(
                "[ldk]\nendpoint = '{endpoint}'\nserver_certificate_file = 'server.pem'\napi_key_file = 'api-key'"
            );
            assert!(GatewayConfig::from_toml(&input).is_ok(), "{endpoint}");
        }
    }

    #[test]
    fn rejects_unknown_fields() {
        let result = GatewayConfig::from_toml("surprise = true");
        assert!(matches!(result, Err(ConfigError::Toml(_))));
    }

    #[test]
    fn configuration_errors_do_not_echo_source_secrets() {
        let canary = "TOP-SECRET-CONFIG-CANARY";
        let result = GatewayConfig::from_toml(&format!("api_key = '{canary}'"));
        assert!(matches!(
            result,
            Err(error) if !error.to_string().contains(canary)
        ));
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
