//! Stable normalized gateway error categories.

use crate::NetworkMismatch;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Stable error category exposed across gateway boundaries.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ErrorCategory {
    /// Request validation failed.
    InvalidArgument,
    /// Caller authentication failed.
    AuthenticationFailed,
    /// Authenticated caller lacks permission.
    AuthorizationDenied,
    /// Requested capability is unsupported.
    UnsupportedCapability,
    /// Backend cannot currently be reached.
    BackendUnavailable,
    /// Backend is reachable but not ready.
    BackendNotReady,
    /// Configured networks differ.
    NetworkMismatch,
    /// On-chain or wallet funds are insufficient.
    InsufficientFunds,
    /// Lightning liquidity is insufficient.
    InsufficientLiquidity,
    /// Invoice has expired.
    InvoiceExpired,
    /// Invoice is already paid.
    InvoiceAlreadyPaid,
    /// Payment is already pending or in flight.
    PaymentInFlight,
    /// Payment authoritatively failed.
    PaymentFailed,
    /// Peer connection failed.
    PeerConnectionFailed,
    /// Channel mutation failed.
    ChannelOperationFailed,
    /// Transport timed out after outcome became uncertain.
    TimeoutWithUnknownOutcome,
    /// Request conflicts with existing state.
    Conflict,
    /// Caller exceeded a configured limit.
    RateLimited,
    /// Unexpected internal error.
    Internal,
}

/// Safe normalized error without backend-specific types or source chains.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct GatewayError {
    /// Stable category.
    pub category: ErrorCategory,
    /// Safe diagnostic message.
    pub message: String,
    /// Whether an authoritative reconciliation query is required.
    pub requires_reconciliation: bool,
}

impl GatewayError {
    /// Constructs an error while enforcing unknown-outcome semantics.
    #[must_use]
    pub fn new(category: ErrorCategory, message: impl Into<String>) -> Self {
        Self {
            category,
            message: message.into(),
            requires_reconciliation: category == ErrorCategory::TimeoutWithUnknownOutcome,
        }
    }
}

impl fmt::Display for GatewayError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:?}: {}", self.category, self.message)
    }
}

impl std::error::Error for GatewayError {}

impl From<NetworkMismatch> for GatewayError {
    fn from(error: NetworkMismatch) -> Self {
        Self::new(ErrorCategory::NetworkMismatch, error.to_string())
    }
}
