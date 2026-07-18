//! Durable gateway operational state backed by `SQLite`.
//!
//! This crate stores gateway idempotency, correlation, reconciliation, and
//! compatibility records. It never stores or reconstructs LDK wallet state.

mod models;
mod sqlite;

pub use models::{
    BackendCompatibilityRecord, OperationReservation, OperationTransition, ReconciliationRecord,
    ReconciliationStatus, ReservationOutcome, RetentionOutcome, StoredIdempotencyRecord,
    StoredOperation,
};
pub use sqlite::{
    BackendCompatibilityRepository, IdempotencyRepository, OperationJournalRepository,
    ReconciliationRepository, SqliteStorage, StorageError, StorageOptions,
};
