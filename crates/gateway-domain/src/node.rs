//! Node identity, health, and balance read models.

use crate::{Amount, Network, NodeId};
use serde::{Deserialize, Serialize};

/// Information identifying a Lightning node and its observed chain state.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct NodeInformation {
    /// Node public key.
    pub node_id: NodeId,
    /// Bitcoin network reported for the node.
    pub network: Network,
    /// Human-readable alias when available.
    pub alias: Option<String>,
    /// Opaque backend version string when available.
    pub backend_version: Option<String>,
    /// Best observed block height.
    pub block_height: Option<u32>,
}

/// Normalized gateway health state.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum HealthState {
    /// All required components are operating normally.
    Healthy,
    /// Service is operating with a known impairment.
    Degraded,
    /// Required functionality is unavailable.
    Unhealthy,
    /// Service initialization is incomplete.
    Starting,
    /// Recovery of authoritative state is underway.
    Reconciling,
    /// Configured and backend networks disagree.
    NetworkMismatch,
    /// Backend authentication failed.
    AuthenticationFailure,
    /// Storage schema requires an operator action.
    MigrationRequired,
    /// Connected backend version is not supported.
    UnsupportedBackendVersion,
}

/// Health observation with safe operator context.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct NodeHealth {
    /// Overall normalized state.
    pub state: HealthState,
    /// Safe explanation that must not contain credentials or raw backend errors.
    pub explanation: Option<String>,
    /// Observation timestamp in Unix milliseconds.
    pub observed_at_ms: u64,
}

/// Balance and liquidity values with explicit absence semantics.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Balance {
    /// Confirmed or otherwise safely spendable on-chain amount when known.
    pub onchain: Option<Amount>,
    /// Lightning balance when the backend provides a meaningful aggregate.
    pub lightning: Option<Amount>,
    /// Inbound capacity when known.
    pub inbound_capacity: Option<Amount>,
    /// Outbound capacity when known.
    pub outbound_capacity: Option<Amount>,
    /// Observation timestamp in Unix milliseconds.
    pub observed_at_ms: u64,
}
