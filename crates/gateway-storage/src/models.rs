use gateway_domain::{
    CapabilitySet, GatewayError, IdempotencyKey, IdempotencyState, Network, OperationKind,
    OperationMetadata, PaymentHash, ReconciliationReason,
};

/// Input used to atomically reserve an idempotency key and journal an operation.
#[derive(Debug)]
pub struct OperationReservation<'a> {
    /// Correlation and caller metadata.
    pub metadata: &'a OperationMetadata,
    /// Kind of mutation being reserved.
    pub operation: OperationKind,
    /// Caller-provided idempotency key.
    pub key: &'a IdempotencyKey,
    /// Digest of the normalized request body.
    pub request_digest: [u8; 32],
    /// Time after which terminal records may be removed.
    pub expires_at_ms: u64,
}

/// Persisted idempotency data with only a one-way hash of the caller key.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredIdempotencyRecord {
    /// Internal database identifier.
    pub id: i64,
    /// Stable caller identity.
    pub caller_id: String,
    /// Mutation kind.
    pub operation: OperationKind,
    /// `SHA-256` of the caller-provided key.
    pub key_hash: [u8; 32],
    /// Digest of the normalized request.
    pub request_digest: [u8; 32],
    /// Durable lifecycle state.
    pub state: IdempotencyState,
    /// Creation time in Unix milliseconds.
    pub created_at_ms: u64,
    /// Last update time in Unix milliseconds.
    pub updated_at_ms: u64,
    /// Retention deadline in Unix milliseconds.
    pub expires_at_ms: u64,
    /// Opaque result reference, when available.
    pub result_reference: Option<String>,
}

/// Persisted operation journal entry.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredOperation {
    /// Stable operation identifier.
    pub operation_id: String,
    /// Associated idempotency record.
    pub idempotency_id: i64,
    /// End-to-end correlation identifier.
    pub correlation_id: String,
    /// Authenticated caller identity.
    pub caller_id: String,
    /// Mutation kind.
    pub operation: OperationKind,
    /// Durable lifecycle state.
    pub state: IdempotencyState,
    /// Creation time in Unix milliseconds.
    pub created_at_ms: u64,
    /// Last update time in Unix milliseconds.
    pub updated_at_ms: u64,
    /// First backend dispatch time.
    pub dispatched_at_ms: Option<u64>,
    /// Authoritative completion time.
    pub completed_at_ms: Option<u64>,
    /// Opaque result reference.
    pub result_reference: Option<String>,
    /// Safe normalized error.
    pub error: Option<GatewayError>,
}

/// Result of an idempotency reservation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ReservationOutcome {
    /// This call durably created the reservation and journal entry.
    Created(StoredOperation),
    /// An identical request was already reserved.
    Existing(StoredOperation),
}

/// Compare-and-set operation state change.
#[derive(Clone, Debug)]
pub struct OperationTransition<'a> {
    /// Operation to update.
    pub operation_id: &'a str,
    /// State the operation must currently have.
    pub expected: IdempotencyState,
    /// Allowed next state.
    pub next: IdempotencyState,
    /// Transition time in Unix milliseconds.
    pub at_ms: u64,
    /// Opaque result reference.
    pub result_reference: Option<&'a str>,
    /// Safe normalized error.
    pub error: Option<&'a GatewayError>,
}

/// Reconciliation queue status.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReconciliationStatus {
    /// Work remains eligible for reconciliation.
    Pending,
    /// An authoritative result resolved the item.
    Resolved,
}

/// Durable reconciliation queue item.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReconciliationRecord {
    /// Stable work-item identifier.
    pub id: String,
    /// Related operation, when known.
    pub operation_id: Option<String>,
    /// Payment hash, when known.
    pub payment_hash: Option<PaymentHash>,
    /// Reason reconciliation is required.
    pub reason: ReconciliationReason,
    /// Queue status.
    pub status: ReconciliationStatus,
    /// Number of completed attempts.
    pub attempts: u32,
    /// Initial observation time in Unix milliseconds.
    pub first_seen_at_ms: u64,
    /// Last update time in Unix milliseconds.
    pub updated_at_ms: u64,
    /// Next eligible attempt.
    pub next_attempt_at_ms: Option<u64>,
    /// Resolution time.
    pub resolved_at_ms: Option<u64>,
    /// Last safe normalized error.
    pub last_error: Option<GatewayError>,
}

/// Last verified compatibility report for a backend identity.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BackendCompatibilityRecord {
    /// Stable configured backend identity, not a credential-bearing URL.
    pub backend_id: String,
    /// Backend implementation kind.
    pub backend_kind: String,
    /// Verified upstream build or commit, when exposed.
    pub upstream_version: Option<String>,
    /// Verified Bitcoin network.
    pub network: Network,
    /// Capability report.
    pub capabilities: CapabilitySet,
    /// Verification time in Unix milliseconds.
    pub checked_at_ms: u64,
    /// Time after which the report must be refreshed.
    pub expires_at_ms: u64,
}

/// Result of applying terminal-record retention.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RetentionOutcome {
    /// Removed operation journal rows.
    pub operations_deleted: u64,
    /// Removed idempotency rows.
    pub idempotency_deleted: u64,
    /// Removed resolved reconciliation rows.
    pub reconciliation_deleted: u64,
    /// Removed expired backend compatibility rows.
    pub compatibility_deleted: u64,
}
