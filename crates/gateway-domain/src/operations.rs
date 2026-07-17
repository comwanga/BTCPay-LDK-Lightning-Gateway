//! Idempotency, reconciliation, and operation metadata.

use crate::{GatewayError, PaymentHash};
use serde::{Deserialize, Serialize};
use std::fmt;
use thiserror::Error;

const MAX_IDEMPOTENCY_KEY_BYTES: usize = 128;

/// Caller-provided idempotency key with a bounded representation.
#[derive(Clone, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(transparent)]
pub struct IdempotencyKey(String);

impl IdempotencyKey {
    /// Validates an idempotency key.
    ///
    /// # Errors
    ///
    /// Returns [`OperationValidationError::InvalidIdempotencyKey`] for an empty
    /// key or one longer than 128 bytes.
    pub fn new(value: impl Into<String>) -> Result<Self, OperationValidationError> {
        let value = value.into();
        if value.is_empty() || value.len() > MAX_IDEMPOTENCY_KEY_BYTES {
            return Err(OperationValidationError::InvalidIdempotencyKey);
        }
        Ok(Self(value))
    }

    /// Returns the key for persistence or comparison at an authorized boundary.
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for IdempotencyKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("IdempotencyKey([REDACTED])")
    }
}

/// Gateway-owned mutation kind.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum OperationKind {
    /// Send an outgoing payment.
    SendPayment,
    /// Open a channel.
    OpenChannel,
    /// Cooperatively close a channel.
    CloseChannel,
    /// Force close a channel.
    ForceCloseChannel,
    /// Purchase or otherwise mutate liquidity.
    MutateLiquidity,
}

/// Durable idempotency lifecycle state.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum IdempotencyState {
    /// Key and request digest are reserved before dispatch.
    Reserved,
    /// Mutation was dispatched and must not be dispatched again automatically.
    Dispatched,
    /// Mutation outcome is unknown and requires reconciliation.
    OutcomeUnknown,
    /// Operation completed with an authoritative result.
    Completed,
    /// Operation failed before backend dispatch.
    FailedBeforeDispatch,
    /// Record is outside its retention window.
    Expired,
}

/// Durable idempotency observation independent from storage rows.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct IdempotencyRecord {
    /// Stable caller identity.
    pub caller_id: String,
    /// Mutation kind.
    pub operation: OperationKind,
    /// Caller-provided key.
    pub key: IdempotencyKey,
    /// Digest of the normalized request body.
    pub request_digest: [u8; 32],
    /// Current durable state.
    pub state: IdempotencyState,
    /// Creation time in Unix milliseconds.
    pub created_at_ms: u64,
    /// Last update time in Unix milliseconds.
    pub updated_at_ms: u64,
    /// Opaque result reference when one exists.
    pub result_reference: Option<String>,
}

impl IdempotencyRecord {
    /// Checks whether a repeated request has the same normalized body.
    ///
    /// # Errors
    ///
    /// Returns [`OperationValidationError::IdempotencyConflict`] when the same
    /// key is reused with a different digest.
    pub fn ensure_same_request(&self, digest: &[u8; 32]) -> Result<(), OperationValidationError> {
        if &self.request_digest == digest {
            Ok(())
        } else {
            Err(OperationValidationError::IdempotencyConflict)
        }
    }
}

/// Reason an observation needs reconciliation.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ReconciliationReason {
    /// Transport ended after dispatch without a definitive result.
    UnknownOutcome,
    /// Event stream disconnected or reported a gap.
    EventGap,
    /// Observations conflict.
    ConflictingObservation,
    /// Recovery after gateway or backend restart.
    RestartRecovery,
}

/// Inspectable reconciliation work item.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ReconciliationItem {
    /// Stable work-item identifier.
    pub id: String,
    /// Payment hash being reconciled when known.
    pub payment_hash: Option<PaymentHash>,
    /// Why reconciliation is required.
    pub reason: ReconciliationReason,
    /// Number of completed attempts.
    pub attempts: u32,
    /// First observation time in Unix milliseconds.
    pub first_seen_at_ms: u64,
    /// Next eligible attempt in Unix milliseconds.
    pub next_attempt_at_ms: Option<u64>,
    /// Last safe normalized error.
    pub last_error: Option<GatewayError>,
}

impl ReconciliationItem {
    /// Increments the attempt count without wrapping.
    ///
    /// # Errors
    ///
    /// Returns [`OperationValidationError::AttemptOverflow`] at `u32::MAX`.
    pub fn record_attempt(&mut self) -> Result<(), OperationValidationError> {
        self.attempts = self
            .attempts
            .checked_add(1)
            .ok_or(OperationValidationError::AttemptOverflow)?;
        Ok(())
    }
}

/// Correlation metadata safe to attach to operations and logs.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct OperationMetadata {
    /// Stable operation identifier.
    pub operation_id: String,
    /// End-to-end correlation identifier.
    pub correlation_id: String,
    /// Authenticated caller identity.
    pub caller_id: String,
    /// Start time in Unix milliseconds.
    pub started_at_ms: u64,
    /// Hash of the idempotency key, never its raw value.
    pub idempotency_key_hash: Option<[u8; 32]>,
}

/// Operation-domain validation error.
#[derive(Clone, Copy, Debug, Error, Eq, PartialEq)]
pub enum OperationValidationError {
    /// Idempotency key is empty or too long.
    #[error("idempotency key must contain between 1 and 128 bytes")]
    InvalidIdempotencyKey,
    /// Existing idempotency key is bound to a different normalized request.
    #[error("idempotency key is already bound to a different request")]
    IdempotencyConflict,
    /// Reconciliation attempt counter would overflow.
    #[error("reconciliation attempt counter overflow")]
    AttemptOverflow,
}
