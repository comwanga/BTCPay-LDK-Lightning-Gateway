//! Peer and channel read models.

use crate::{Amount, NodeId, SocketAddress};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Opaque channel identifier with a bounded textual representation.
#[derive(Clone, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(transparent)]
pub struct ChannelId(String);

impl ChannelId {
    /// Creates a channel identifier.
    ///
    /// # Errors
    ///
    /// Returns [`ChannelValidationError`] for an empty value or one longer than
    /// 128 bytes.
    pub fn new(value: impl Into<String>) -> Result<Self, ChannelValidationError> {
        let value = value.into();
        if value.is_empty() || value.len() > 128 {
            return Err(ChannelValidationError::InvalidChannelId);
        }
        Ok(Self(value))
    }

    /// Returns the opaque identifier.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Normalized peer connection state.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum PeerState {
    /// Connection is being established.
    Connecting,
    /// Peer is connected.
    Connected,
    /// Peer is disconnected.
    Disconnected,
    /// State is not available or not understood.
    Unknown,
}

/// Peer observation.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Peer {
    /// Counterparty public key.
    pub node_id: NodeId,
    /// IP endpoint when known.
    pub address: Option<SocketAddress>,
    /// Normalized connection state.
    pub state: PeerState,
    /// Observation timestamp in Unix milliseconds.
    pub observed_at_ms: u64,
}

/// Normalized channel lifecycle state.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ChannelState {
    /// State is unavailable or unknown to this gateway version.
    Unknown,
    /// Funding has been initiated but not broadcast or accepted.
    PendingOpen,
    /// Funding is awaiting required confirmations.
    AwaitingConfirmations,
    /// Channel is usable.
    Active,
    /// Channel exists but is not currently usable.
    Inactive,
    /// Cooperative closure is underway.
    Closing,
    /// Force closure is underway.
    ForceClosing,
    /// Channel is closed.
    Closed,
}

/// Channel observation with capacity values that remain optional when absent.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Channel {
    /// Gateway-stable opaque channel identifier.
    pub id: ChannelId,
    /// Counterparty node public key.
    pub counterparty: NodeId,
    /// Normalized state.
    pub state: ChannelState,
    /// Original funding amount when known.
    pub funding_amount: Option<Amount>,
    /// Inbound capacity when available.
    pub inbound_capacity: Option<Amount>,
    /// Outbound capacity when available.
    pub outbound_capacity: Option<Amount>,
    /// Whether the channel is announced when known.
    pub is_public: Option<bool>,
    /// Observation timestamp in Unix milliseconds.
    pub observed_at_ms: u64,
}

/// Channel value validation error.
#[derive(Clone, Copy, Debug, Error, Eq, PartialEq)]
pub enum ChannelValidationError {
    /// Channel identifier length is outside the supported bound.
    #[error("channel ID must contain between 1 and 128 bytes")]
    InvalidChannelId,
}
