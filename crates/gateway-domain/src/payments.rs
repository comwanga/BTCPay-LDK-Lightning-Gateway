//! Inbound and outgoing payment read models and state rules.

use crate::{Amount, Network, NodeId, PaymentHash};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Normalized payment lifecycle state.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum PaymentState {
    /// No authoritative state is known.
    Unknown,
    /// The payment or invoice was created locally.
    Created,
    /// The backend accepted the operation but it has not completed.
    Pending,
    /// Funds are actively in flight.
    InFlight,
    /// Payment completed successfully.
    Succeeded,
    /// Authoritative terminal failure.
    Failed,
    /// Operation was deliberately abandoned.
    Abandoned,
    /// Invoice or operation expired.
    Expired,
    /// Conflicting or incomplete observations require an authoritative query.
    RequiresReconciliation,
}

impl PaymentState {
    /// Returns whether this state is a definitive terminal outcome.
    #[must_use]
    pub const fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Succeeded | Self::Failed | Self::Abandoned | Self::Expired
        )
    }

    /// Validates a normalized state transition.
    ///
    /// Repeated observations are idempotent. Reconciliation may be entered from
    /// any state and may resolve to any authoritative observation.
    ///
    /// # Errors
    ///
    /// Returns [`PaymentTransitionError`] for regressions and conflicting
    /// terminal outcomes.
    pub fn transition_to(self, next: Self) -> Result<Self, PaymentTransitionError> {
        let allowed = self == next
            || next == Self::RequiresReconciliation
            || self == Self::RequiresReconciliation
            || matches!(
                (self, next),
                (
                    Self::Unknown,
                    Self::Created | Self::Pending | Self::InFlight
                ) | (
                    Self::Created,
                    Self::Pending | Self::InFlight | Self::Expired | Self::Abandoned
                ) | (
                    Self::Pending,
                    Self::InFlight
                        | Self::Succeeded
                        | Self::Failed
                        | Self::Abandoned
                        | Self::Expired
                ) | (
                    Self::InFlight,
                    Self::Succeeded | Self::Failed | Self::Abandoned | Self::Expired
                )
            );
        if allowed {
            Ok(next)
        } else {
            Err(PaymentTransitionError {
                from: self,
                to: next,
            })
        }
    }
}

/// Invalid normalized payment state transition.
#[derive(Clone, Copy, Debug, Error, Eq, PartialEq)]
#[error("invalid payment state transition from {from:?} to {to:?}")]
pub struct PaymentTransitionError {
    /// Previously recorded state.
    pub from: PaymentState,
    /// Newly observed state.
    pub to: PaymentState,
}

/// Invoice status independent from a backend's event enum.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum InvoiceStatus {
    /// Invoice is awaiting payment.
    Unpaid,
    /// Invoice has been paid.
    Paid,
    /// Invoice expired before settlement.
    Expired,
    /// Authoritative status is not available.
    Unknown,
}

/// Validated invoice metadata observed or created through the gateway.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Invoice {
    /// Gateway/backend-stable invoice identifier.
    pub id: String,
    /// Encoded invoice string. Cryptographic BOLT11 validation belongs at a
    /// later boundary and is not implied by this model.
    pub encoded: String,
    /// Payment hash when available.
    pub payment_hash: Option<PaymentHash>,
    /// Requested amount; `None` represents an amountless invoice.
    pub amount: Option<Amount>,
    /// Invoice network.
    pub network: Network,
    /// Payee node when decoded and available.
    pub payee: Option<NodeId>,
    /// Creation timestamp in Unix milliseconds.
    pub created_at_ms: u64,
    /// Expiration timestamp in Unix milliseconds.
    pub expires_at_ms: u64,
    /// Current normalized status.
    pub status: InvoiceStatus,
}

impl Invoice {
    /// Validates bounded identifiers, encoded size, and timestamp ordering.
    ///
    /// This does not claim cryptographic BOLT11 validation.
    ///
    /// # Errors
    ///
    /// Returns [`InvoiceValidationError`] for an empty/oversized identifier,
    /// empty/oversized encoding, or expiration not later than creation.
    pub fn validate(&self) -> Result<(), InvoiceValidationError> {
        if self.id.is_empty() || self.id.len() > 128 {
            return Err(InvoiceValidationError::InvalidId);
        }
        if self.encoded.is_empty() || self.encoded.len() > 8_192 {
            return Err(InvoiceValidationError::InvalidEncoding);
        }
        if self.expires_at_ms <= self.created_at_ms {
            return Err(InvoiceValidationError::InvalidExpiration);
        }
        Ok(())
    }
}

/// Invoice metadata validation error.
#[derive(Clone, Copy, Debug, Error, Eq, PartialEq)]
pub enum InvoiceValidationError {
    /// Invoice identifier is empty or exceeds 128 bytes.
    #[error("invoice ID must contain between 1 and 128 bytes")]
    InvalidId,
    /// Encoded invoice is empty or exceeds 8192 bytes.
    #[error("encoded invoice must contain between 1 and 8192 bytes")]
    InvalidEncoding,
    /// Expiration is not later than creation.
    #[error("invoice expiration must be later than creation")]
    InvalidExpiration,
}

/// Observed inbound payment.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct InboundPayment {
    /// Payment hash.
    pub payment_hash: PaymentHash,
    /// Related invoice identifier when available.
    pub invoice_id: Option<String>,
    /// Amount received when known.
    pub amount: Option<Amount>,
    /// Normalized state.
    pub state: PaymentState,
    /// Most recent observation time in Unix milliseconds.
    pub observed_at_ms: u64,
}

/// Observed outgoing payment.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct OutgoingPayment {
    /// Payment hash when known.
    pub payment_hash: Option<PaymentHash>,
    /// Requested amount when decoded or supplied.
    pub amount: Option<Amount>,
    /// Fee paid when known after completion.
    pub fee_paid: Option<Amount>,
    /// Normalized state.
    pub state: PaymentState,
    /// Safe normalized failure explanation.
    pub failure_message: Option<String>,
    /// Most recent observation time in Unix milliseconds.
    pub observed_at_ms: u64,
}
