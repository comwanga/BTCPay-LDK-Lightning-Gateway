//! Validated primitive values shared by gateway domain models.

use serde::{Deserialize, Serialize};
use std::{fmt, net::SocketAddr, str::FromStr};
use thiserror::Error;

/// Milli-satoshi amount with checked arithmetic.
#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct Amount(u64);

impl Amount {
    /// Zero milli-satoshis.
    pub const ZERO: Self = Self(0);
    /// Maximum number of milli-satoshis implied by Bitcoin's supply limit.
    pub const MAX: Self = Self(2_100_000_000_000_000_000);

    /// Constructs an amount from milli-satoshis within the Bitcoin supply limit.
    #[must_use]
    pub const fn try_from_msat(msat: u64) -> Option<Self> {
        if msat <= Self::MAX.0 {
            Some(Self(msat))
        } else {
            None
        }
    }

    /// Returns the amount in milli-satoshis.
    #[must_use]
    pub const fn msat(self) -> u64 {
        self.0
    }

    /// Adds two amounts without wrapping.
    #[must_use]
    pub fn checked_add(self, other: Self) -> Option<Self> {
        self.0.checked_add(other.0).and_then(Self::try_from_msat)
    }

    /// Converts whole satoshis to milli-satoshis without wrapping.
    #[must_use]
    pub fn checked_from_sat(sat: u64) -> Option<Self> {
        sat.checked_mul(1_000).and_then(Self::try_from_msat)
    }
}

impl<'de> Deserialize<'de> for Amount {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = u64::deserialize(deserializer)?;
        Self::try_from_msat(value)
            .ok_or_else(|| serde::de::Error::custom("amount exceeds Bitcoin supply limit"))
    }
}

/// Bitcoin network understood by the gateway.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Network {
    /// Bitcoin mainnet.
    Mainnet,
    /// Bitcoin testnet.
    Testnet,
    /// Bitcoin signet.
    Signet,
    /// Bitcoin regtest.
    Regtest,
}

impl Network {
    /// Ensures two configured network values agree.
    ///
    /// # Errors
    ///
    /// Returns [`NetworkMismatch`] when `self` differs from `actual`.
    pub fn ensure_matches(self, actual: Self) -> Result<(), NetworkMismatch> {
        if self == actual {
            Ok(())
        } else {
            Err(NetworkMismatch {
                expected: self,
                actual,
            })
        }
    }
}

/// Configured and observed Bitcoin networks differ.
#[derive(Clone, Copy, Debug, Error, Eq, PartialEq)]
#[error("network mismatch: expected {expected:?}, observed {actual:?}")]
pub struct NetworkMismatch {
    /// Configured network.
    pub expected: Network,
    /// Backend or invoice network.
    pub actual: Network,
}

/// Compressed secp256k1 node public key.
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub struct NodeId([u8; 33]);

impl NodeId {
    /// Validates a compressed public-key encoding.
    ///
    /// # Errors
    ///
    /// Returns [`PrimitiveError::InvalidNodeId`] unless the value is 33 bytes
    /// and begins with compressed-key prefix `02` or `03`.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, PrimitiveError> {
        if bytes.len() != 33
            || !matches!(bytes.first(), Some(2 | 3))
            || secp256k1::PublicKey::from_slice(bytes).is_err()
        {
            return Err(PrimitiveError::InvalidNodeId);
        }
        let mut value = [0_u8; 33];
        value.copy_from_slice(bytes);
        Ok(Self(value))
    }

    /// Returns the compressed public-key bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 33] {
        &self.0
    }
}

impl fmt::Debug for NodeId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "NodeId({})", Hex(&self.0))
    }
}

impl Serialize for NodeId {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_bytes(&self.0)
    }
}

impl<'de> Deserialize<'de> for NodeId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let bytes = Vec::<u8>::deserialize(deserializer)?;
        Self::from_bytes(&bytes).map_err(serde::de::Error::custom)
    }
}

/// Thirty-two-byte payment hash.
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub struct PaymentHash([u8; 32]);

impl PaymentHash {
    /// Validates a payment-hash byte sequence.
    ///
    /// # Errors
    ///
    /// Returns [`PrimitiveError::InvalidPaymentHash`] for a non-32-byte value.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, PrimitiveError> {
        let value = <[u8; 32]>::try_from(bytes).map_err(|_| PrimitiveError::InvalidPaymentHash)?;
        Ok(Self(value))
    }

    /// Returns the hash bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

impl fmt::Debug for PaymentHash {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "PaymentHash({})", Hex(&self.0))
    }
}

impl Serialize for PaymentHash {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_bytes(&self.0)
    }
}

impl<'de> Deserialize<'de> for PaymentHash {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let bytes = Vec::<u8>::deserialize(deserializer)?;
        Self::from_bytes(&bytes).map_err(serde::de::Error::custom)
    }
}

/// Validated IP socket address used for peer connections.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(transparent)]
pub struct SocketAddress(SocketAddr);

impl SocketAddress {
    /// Parses an IP socket address.
    ///
    /// # Errors
    ///
    /// Returns [`PrimitiveError::InvalidSocketAddress`] for hostnames, missing
    /// ports, port zero, or malformed addresses.
    pub fn parse(value: &str) -> Result<Self, PrimitiveError> {
        let address =
            SocketAddr::from_str(value).map_err(|_| PrimitiveError::InvalidSocketAddress)?;
        if address.port() == 0 {
            return Err(PrimitiveError::InvalidSocketAddress);
        }
        Ok(Self(address))
    }

    /// Returns the socket address.
    #[must_use]
    pub const fn get(self) -> SocketAddr {
        self.0
    }
}

/// Primitive validation error.
#[derive(Clone, Copy, Debug, Error, Eq, PartialEq)]
pub enum PrimitiveError {
    /// Node ID is not a compressed 33-byte key.
    #[error("node ID must be a 33-byte compressed public key")]
    InvalidNodeId,
    /// Payment hash is not 32 bytes.
    #[error("payment hash must be exactly 32 bytes")]
    InvalidPaymentHash,
    /// Socket address is invalid or has port zero.
    #[error("socket address must be a valid IP address with a non-zero port")]
    InvalidSocketAddress,
}

struct Hex<'a>(&'a [u8]);

impl fmt::Display for Hex<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for byte in self.0 {
            write!(formatter, "{byte:02x}")?;
        }
        Ok(())
    }
}
