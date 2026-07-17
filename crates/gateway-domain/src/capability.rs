//! Capability discovery values.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

/// Stable gateway capability identifier.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum CapabilityId {
    /// Retrieve node information.
    NodeInfo,
    /// Retrieve health.
    NodeHealth,
    /// Retrieve balances.
    NodeBalances,
    /// Retrieve backend API/build version.
    NodeApiVersion,
    /// Create a fixed-amount BOLT11 invoice.
    InvoiceCreate,
    /// Create an amountless BOLT11 invoice.
    InvoiceCreateAmountless,
    /// Decode a BOLT11 invoice.
    InvoiceDecode,
    /// Look up inbound payment state.
    InvoiceLookupPayment,
    /// Cancel an invoice.
    InvoiceCancel,
    /// Send a fixed-amount BOLT11 payment.
    PaymentSend,
    /// Send an amountless BOLT11 payment with a supplied amount.
    PaymentSendAmountless,
    /// Look up outgoing payment state.
    PaymentLookup,
    /// Constrain or estimate fees.
    PaymentFeeConstraint,
    /// Abandon an outgoing payment.
    PaymentAbandon,
    /// Send a spontaneous payment.
    PaymentKeysend,
    /// List peers.
    PeerList,
    /// Connect a peer.
    PeerConnect,
    /// Disconnect a peer.
    PeerDisconnect,
    /// List channels.
    ChannelList,
    /// Open a channel.
    ChannelOpen,
    /// Cooperatively close a channel.
    ChannelClose,
    /// Force close a channel.
    ChannelForceClose,
    /// Configure a channel.
    ChannelConfigure,
    /// Splice channel funds.
    ChannelSplice,
    /// Retrieve a liquidity snapshot.
    LiquiditySnapshot,
    /// LSPS1 client capability.
    Lsps1Client,
    /// LSPS1 service capability.
    Lsps1Service,
    /// LSPS2 client capability.
    Lsps2Client,
    /// LSPS2 service capability.
    Lsps2Service,
}

/// Capability support state.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum CapabilityState {
    /// Verified and enabled.
    Supported,
    /// Verified absent.
    Unsupported,
    /// Temporarily unavailable.
    Unavailable,
    /// Available only under an explicit experimental policy.
    Experimental,
    /// Support has not been verified.
    Unknown,
    /// Available only for particular backend versions.
    VersionRestricted,
    /// Present but disabled by configuration.
    ConfigurationDisabled,
}

impl CapabilityState {
    /// Returns whether normal invocation is permitted.
    #[must_use]
    pub const fn can_invoke(self) -> bool {
        matches!(self, Self::Supported)
    }
}

/// Capability report entry.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Capability {
    /// Stable capability identifier.
    pub id: CapabilityId,
    /// Current support state.
    pub state: CapabilityState,
    /// Safe human-readable explanation.
    pub explanation: Option<String>,
    /// Opaque upstream API/version requirement.
    pub upstream_requirement: Option<String>,
}

/// Deduplicated capability report.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct CapabilitySet(BTreeMap<CapabilityId, Capability>);

impl CapabilitySet {
    /// Builds a set and rejects duplicate identifiers.
    ///
    /// # Errors
    ///
    /// Returns [`CapabilityError::Duplicate`] when an identifier occurs more
    /// than once.
    pub fn new(values: impl IntoIterator<Item = Capability>) -> Result<Self, CapabilityError> {
        let mut entries = BTreeMap::new();
        for capability in values {
            let id = capability.id;
            if entries.insert(id, capability).is_some() {
                return Err(CapabilityError::Duplicate(id));
            }
        }
        Ok(Self(entries))
    }

    /// Looks up a capability report entry.
    #[must_use]
    pub fn get(&self, id: CapabilityId) -> Option<&Capability> {
        self.0.get(&id)
    }

    /// Returns whether this report authorizes normal invocation.
    #[must_use]
    pub fn can_invoke(&self, id: CapabilityId) -> bool {
        self.get(id).is_some_and(|value| value.state.can_invoke())
    }
}

/// Invalid capability report.
#[derive(Clone, Copy, Debug, Error, Eq, PartialEq)]
pub enum CapabilityError {
    /// A capability identifier was reported more than once.
    #[error("duplicate capability entry: {0:?}")]
    Duplicate(CapabilityId),
}
