use crate::models::{
    BackendCompatibilityRecord, OperationReservation, OperationTransition, ReconciliationRecord,
    ReconciliationStatus, ReservationOutcome, RetentionOutcome, StoredIdempotencyRecord,
    StoredOperation,
};
use gateway_domain::{
    GatewayError, IdempotencyState, Network, OperationKind, PaymentHash, ReconciliationReason,
};
use sha2::{Digest, Sha256};
use sqlx::{
    Row, Sqlite, SqlitePool, Transaction,
    migrate::{Migration, MigrationType, Migrator},
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
};
use std::{borrow::Cow, path::PathBuf, sync::LazyLock, time::Duration};
use thiserror::Error;

mod sqlx {
    pub use sqlx_core::{
        Error, error, migrate, query::query, query_scalar::query_scalar, row::Row,
        transaction::Transaction,
    };
    pub use sqlx_sqlite::{Sqlite, SqlitePool};

    pub mod sqlite {
        pub use sqlx_sqlite::{
            SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteRow,
            SqliteSynchronous,
        };
    }
}

static MIGRATOR: LazyLock<Migrator> = LazyLock::new(|| Migrator {
    migrations: Cow::Owned(vec![Migration::new(
        1,
        Cow::Borrowed("operational state"),
        MigrationType::Simple,
        Cow::Borrowed(include_str!("../migrations/0001_operational_state.sql")),
        false,
    )]),
    ..Migrator::DEFAULT
});

/// `SQLite` connection and durability configuration.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StorageOptions {
    /// Database file path.
    pub path: PathBuf,
    /// Maximum time to wait for a `SQLite` lock.
    pub busy_timeout: Duration,
    /// Maximum connection count.
    pub max_connections: u32,
}

impl StorageOptions {
    /// Creates options with conservative local defaults.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            busy_timeout: Duration::from_secs(5),
            max_connections: 4,
        }
    }
}

/// Sanitized storage failure.
#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum StorageError {
    /// Storage configuration is invalid.
    #[error("invalid storage configuration")]
    InvalidConfiguration,
    /// The database cannot be opened for writing.
    #[error("gateway database is read-only")]
    ReadOnly,
    /// `SQLite` remained locked beyond the configured timeout.
    #[error("gateway database is busy")]
    Busy,
    /// Migration history or schema application failed.
    #[error("gateway database migration failed")]
    Migration,
    /// Integrity or foreign-key checks failed.
    #[error("gateway database integrity check failed")]
    Integrity,
    /// Existing idempotency identity is bound to another request body.
    #[error("idempotency key is already bound to a different request")]
    IdempotencyConflict,
    /// A durable record was not found.
    #[error("storage record was not found")]
    NotFound,
    /// A compare-and-set transition observed another state.
    #[error("storage state changed concurrently")]
    StateConflict,
    /// A requested lifecycle transition is invalid.
    #[error("invalid operation state transition")]
    InvalidTransition,
    /// Stored data does not satisfy the current domain contract.
    #[error("gateway database contains invalid operational data")]
    InvalidData,
    /// A database operation failed without safe caller-facing detail.
    #[error("gateway database operation failed")]
    Database,
}

/// Migrated, integrity-checked `SQLite` operational store.
#[derive(Clone, Debug)]
pub struct SqliteStorage {
    pool: SqlitePool,
}

impl SqliteStorage {
    /// Opens the database, applies embedded migrations, and verifies integrity.
    ///
    /// # Errors
    ///
    /// Returns a sanitized storage error when configuration, opening,
    /// migration, or integrity verification fails.
    pub async fn open(options: StorageOptions) -> Result<Self, StorageError> {
        if options.path.as_os_str().is_empty()
            || options.busy_timeout.is_zero()
            || options.max_connections == 0
        {
            return Err(StorageError::InvalidConfiguration);
        }

        let connect_options = SqliteConnectOptions::new()
            .filename(&options.path)
            .create_if_missing(true)
            .foreign_keys(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Full)
            .busy_timeout(options.busy_timeout)
            .pragma("trusted_schema", "OFF");
        let pool = SqlitePoolOptions::new()
            .max_connections(options.max_connections)
            .connect_with(connect_options)
            .await
            .map_err(map_database_error)?;

        if MIGRATOR.run(&pool).await.is_err() {
            pool.close().await;
            return Err(StorageError::Migration);
        }

        let writable = verify_writable(&pool).await;
        if let Err(error) = writable {
            pool.close().await;
            return Err(error);
        }

        let storage = Self { pool };
        if let Err(error) = storage.verify_integrity().await {
            storage.pool.close().await;
            return Err(error);
        }
        Ok(storage)
    }

    /// Returns the idempotency repository.
    #[must_use]
    pub const fn idempotency(&self) -> IdempotencyRepository<'_> {
        IdempotencyRepository { storage: self }
    }

    /// Returns the operation journal repository.
    #[must_use]
    pub const fn operations(&self) -> OperationJournalRepository<'_> {
        OperationJournalRepository { storage: self }
    }

    /// Returns the reconciliation repository.
    #[must_use]
    pub const fn reconciliation(&self) -> ReconciliationRepository<'_> {
        ReconciliationRepository { storage: self }
    }

    /// Returns the backend compatibility repository.
    #[must_use]
    pub const fn compatibility(&self) -> BackendCompatibilityRepository<'_> {
        BackendCompatibilityRepository { storage: self }
    }

    /// Runs `SQLite` integrity and foreign-key checks.
    ///
    /// # Errors
    ///
    /// Returns [`StorageError::Integrity`] when either check reports damage.
    pub async fn verify_integrity(&self) -> Result<(), StorageError> {
        let result: String = sqlx::query_scalar("PRAGMA integrity_check")
            .fetch_one(&self.pool)
            .await
            .map_err(map_integrity_error)?;
        if result != "ok" {
            return Err(StorageError::Integrity);
        }
        let foreign_key_violation = sqlx::query("PRAGMA foreign_key_check")
            .fetch_optional(&self.pool)
            .await
            .map_err(map_integrity_error)?;
        if foreign_key_violation.is_some() {
            return Err(StorageError::Integrity);
        }
        Ok(())
    }

    /// Deletes only terminal records past their configured retention deadline.
    ///
    /// Unknown-outcome and pending reconciliation records are deliberately
    /// retained regardless of age.
    ///
    /// # Errors
    ///
    /// Returns a sanitized database error when cleanup cannot commit atomically.
    pub async fn apply_retention(
        &self,
        now_ms: u64,
        resolved_reconciliation_before_ms: u64,
    ) -> Result<RetentionOutcome, StorageError> {
        if resolved_reconciliation_before_ms > now_ms {
            return Err(StorageError::InvalidConfiguration);
        }
        let now = to_i64(now_ms)?;
        let reconciliation_cutoff = to_i64(resolved_reconciliation_before_ms)?;
        let mut transaction = self.pool.begin().await.map_err(map_database_error)?;
        let reconciliation_deleted = sqlx::query(
            "DELETE FROM reconciliation_items WHERE status = 'resolved' AND resolved_at_ms < ?",
        )
        .bind(reconciliation_cutoff)
        .execute(&mut *transaction)
        .await
        .map_err(map_database_error)?
        .rows_affected();
        let operations_deleted = sqlx::query(
            "DELETE FROM operation_journal WHERE idempotency_id IN (
                SELECT id FROM idempotency_records
                WHERE expires_at_ms < ? AND state IN ('completed', 'failed_before_dispatch', 'expired')
            )",
        )
        .bind(now)
        .execute(&mut *transaction)
        .await
        .map_err(map_database_error)?
        .rows_affected();
        let idempotency_deleted = sqlx::query(
            "DELETE FROM idempotency_records
             WHERE expires_at_ms < ? AND state IN ('completed', 'failed_before_dispatch', 'expired')",
        )
        .bind(now)
        .execute(&mut *transaction)
        .await
        .map_err(map_database_error)?
        .rows_affected();
        let compatibility_deleted =
            sqlx::query("DELETE FROM backend_compatibility_state WHERE expires_at_ms < ?")
                .bind(now)
                .execute(&mut *transaction)
                .await
                .map_err(map_database_error)?
                .rows_affected();
        transaction.commit().await.map_err(map_database_error)?;
        Ok(RetentionOutcome {
            operations_deleted,
            idempotency_deleted,
            reconciliation_deleted,
            compatibility_deleted,
        })
    }

    /// Closes all pooled connections.
    pub async fn close(&self) {
        self.pool.close().await;
    }
}

async fn verify_writable(pool: &SqlitePool) -> Result<(), StorageError> {
    let mut connection = pool.acquire().await.map_err(map_database_error)?;
    sqlx::query("BEGIN IMMEDIATE")
        .execute(&mut *connection)
        .await
        .map_err(map_database_error)?;
    sqlx::query("ROLLBACK")
        .execute(&mut *connection)
        .await
        .map_err(map_database_error)?;
    Ok(())
}

/// Atomic idempotency reservation repository.
#[derive(Clone, Copy, Debug)]
pub struct IdempotencyRepository<'a> {
    storage: &'a SqliteStorage,
}

impl IdempotencyRepository<'_> {
    /// Reserves a request and writes its journal entry in one transaction.
    ///
    /// # Errors
    ///
    /// Returns [`StorageError::IdempotencyConflict`] for a reused key with a
    /// different request digest.
    pub async fn reserve_operation(
        &self,
        reservation: OperationReservation<'_>,
    ) -> Result<ReservationOutcome, StorageError> {
        validate_reservation(&reservation)?;
        let key_hash: [u8; 32] = Sha256::digest(reservation.key.expose()).into();
        let operation = operation_to_str(reservation.operation)?;
        let created_at = to_i64(reservation.metadata.started_at_ms)?;
        let expires_at = to_i64(reservation.expires_at_ms)?;
        let mut transaction = self
            .storage
            .pool
            .begin()
            .await
            .map_err(map_database_error)?;

        let inserted = sqlx::query(
            "INSERT INTO idempotency_records (
                caller_id, operation, key_hash, request_digest, state,
                created_at_ms, updated_at_ms, expires_at_ms
             ) VALUES (?, ?, ?, ?, 'reserved', ?, ?, ?)
             ON CONFLICT(caller_id, operation, key_hash) DO NOTHING",
        )
        .bind(&reservation.metadata.caller_id)
        .bind(operation)
        .bind(key_hash.as_slice())
        .bind(reservation.request_digest.as_slice())
        .bind(created_at)
        .bind(created_at)
        .bind(expires_at)
        .execute(&mut *transaction)
        .await
        .map_err(map_database_error)?;

        if inserted.rows_affected() == 0 {
            let idempotency = fetch_idempotency_by_identity(
                &mut transaction,
                &reservation.metadata.caller_id,
                operation,
                &key_hash,
            )
            .await?;
            if idempotency.request_digest != reservation.request_digest {
                return Err(StorageError::IdempotencyConflict);
            }
            let operation =
                fetch_operation_by_idempotency(&mut transaction, idempotency.id).await?;
            transaction.commit().await.map_err(map_database_error)?;
            return Ok(ReservationOutcome::Existing(operation));
        }

        let idempotency_id = inserted.last_insert_rowid();
        sqlx::query(
            "INSERT INTO operation_journal (
                operation_id, idempotency_id, correlation_id, caller_id,
                operation, state, created_at_ms, updated_at_ms
             ) VALUES (?, ?, ?, ?, ?, 'reserved', ?, ?)",
        )
        .bind(&reservation.metadata.operation_id)
        .bind(idempotency_id)
        .bind(&reservation.metadata.correlation_id)
        .bind(&reservation.metadata.caller_id)
        .bind(operation)
        .bind(created_at)
        .bind(created_at)
        .execute(&mut *transaction)
        .await
        .map_err(map_database_error)?;
        let operation =
            fetch_operation(&mut transaction, &reservation.metadata.operation_id).await?;
        transaction.commit().await.map_err(map_database_error)?;
        Ok(ReservationOutcome::Created(operation))
    }

    /// Looks up a record using the same caller/operation/key identity.
    ///
    /// # Errors
    ///
    /// Returns [`StorageError::NotFound`] when no reservation exists.
    pub async fn get(
        &self,
        caller_id: &str,
        operation: OperationKind,
        key: &gateway_domain::IdempotencyKey,
    ) -> Result<StoredIdempotencyRecord, StorageError> {
        let key_hash: [u8; 32] = Sha256::digest(key.expose()).into();
        let row = sqlx::query(
            "SELECT id, caller_id, operation, key_hash, request_digest, state,
                    created_at_ms, updated_at_ms, expires_at_ms, result_reference
             FROM idempotency_records
             WHERE caller_id = ? AND operation = ? AND key_hash = ?",
        )
        .bind(caller_id)
        .bind(operation_to_str(operation)?)
        .bind(key_hash.as_slice())
        .fetch_optional(&self.storage.pool)
        .await
        .map_err(map_database_error)?
        .ok_or(StorageError::NotFound)?;
        decode_idempotency(&row)
    }
}

/// Durable operation journal repository.
#[derive(Clone, Copy, Debug)]
pub struct OperationJournalRepository<'a> {
    storage: &'a SqliteStorage,
}

impl OperationJournalRepository<'_> {
    /// Looks up an operation by stable identifier.
    ///
    /// # Errors
    ///
    /// Returns a sanitized error when the record is absent or invalid.
    pub async fn get(&self, operation_id: &str) -> Result<StoredOperation, StorageError> {
        let row = sqlx::query(OPERATION_SELECT)
            .bind(operation_id)
            .fetch_optional(&self.storage.pool)
            .await
            .map_err(map_database_error)?
            .ok_or(StorageError::NotFound)?;
        decode_operation(&row)
    }

    /// Atomically compare-and-sets both operation and idempotency states.
    ///
    /// # Errors
    ///
    /// Returns a sanitized error for invalid or concurrent transitions.
    pub async fn transition(
        &self,
        transition: OperationTransition<'_>,
    ) -> Result<StoredOperation, StorageError> {
        if !valid_transition(transition.expected, transition.next) {
            return Err(StorageError::InvalidTransition);
        }
        let at_ms = to_i64(transition.at_ms)?;
        let error_json = transition
            .error
            .map(serde_json::to_string)
            .transpose()
            .map_err(|_| StorageError::InvalidData)?;
        let mut transaction = self
            .storage
            .pool
            .begin()
            .await
            .map_err(map_database_error)?;
        let current = fetch_operation(&mut transaction, transition.operation_id).await?;
        if current.state != transition.expected || transition.at_ms < current.updated_at_ms {
            return Err(StorageError::StateConflict);
        }
        let next = state_to_str(transition.next)?;
        let expected = state_to_str(transition.expected)?;
        let changed = sqlx::query(
            "UPDATE operation_journal SET
                state = ?, updated_at_ms = ?,
                dispatched_at_ms = CASE WHEN ? = 'dispatched' AND dispatched_at_ms IS NULL THEN ? ELSE dispatched_at_ms END,
                completed_at_ms = CASE WHEN ? IN ('completed', 'failed_before_dispatch') THEN ? ELSE completed_at_ms END,
                result_reference = COALESCE(?, result_reference), error_json = ?
             WHERE operation_id = ? AND state = ?",
        )
        .bind(next)
        .bind(at_ms)
        .bind(next)
        .bind(at_ms)
        .bind(next)
        .bind(at_ms)
        .bind(transition.result_reference)
        .bind(error_json)
        .bind(transition.operation_id)
        .bind(expected)
        .execute(&mut *transaction)
        .await
        .map_err(map_database_error)?;
        if changed.rows_affected() != 1 {
            return Err(StorageError::StateConflict);
        }
        let changed = sqlx::query(
            "UPDATE idempotency_records SET state = ?, updated_at_ms = ?,
                    result_reference = COALESCE(?, result_reference)
             WHERE id = ? AND state = ?",
        )
        .bind(next)
        .bind(at_ms)
        .bind(transition.result_reference)
        .bind(current.idempotency_id)
        .bind(expected)
        .execute(&mut *transaction)
        .await
        .map_err(map_database_error)?;
        if changed.rows_affected() != 1 {
            return Err(StorageError::StateConflict);
        }
        let operation = fetch_operation(&mut transaction, transition.operation_id).await?;
        transaction.commit().await.map_err(map_database_error)?;
        Ok(operation)
    }
}

/// Durable reconciliation queue repository.
#[derive(Clone, Copy, Debug)]
pub struct ReconciliationRepository<'a> {
    storage: &'a SqliteStorage,
}

impl ReconciliationRepository<'_> {
    /// Inserts a reconciliation item. Stable IDs deduplicate observations.
    ///
    /// # Errors
    ///
    /// Returns a sanitized error for invalid data or database failure.
    pub async fn enqueue(&self, item: &ReconciliationRecord) -> Result<bool, StorageError> {
        validate_reconciliation(item)?;
        let last_error = item
            .last_error
            .as_ref()
            .map(serde_json::to_string)
            .transpose()
            .map_err(|_| StorageError::InvalidData)?;
        let result = sqlx::query(
            "INSERT INTO reconciliation_items (
                id, operation_id, payment_hash, reason, status, attempts,
                first_seen_at_ms, updated_at_ms, next_attempt_at_ms,
                resolved_at_ms, last_error_json
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(id) DO NOTHING",
        )
        .bind(&item.id)
        .bind(&item.operation_id)
        .bind(
            item.payment_hash
                .as_ref()
                .map(PaymentHash::as_bytes)
                .map(<[u8; 32]>::as_slice),
        )
        .bind(reason_to_str(item.reason)?)
        .bind(reconciliation_status_to_str(item.status))
        .bind(i64::from(item.attempts))
        .bind(to_i64(item.first_seen_at_ms)?)
        .bind(to_i64(item.updated_at_ms)?)
        .bind(item.next_attempt_at_ms.map(to_i64).transpose()?)
        .bind(item.resolved_at_ms.map(to_i64).transpose()?)
        .bind(last_error)
        .execute(&self.storage.pool)
        .await
        .map_err(map_database_error)?;
        Ok(result.rows_affected() == 1)
    }

    /// Returns pending work due at or before `now_ms`, oldest first.
    ///
    /// # Errors
    ///
    /// Returns a sanitized error for invalid limits or stored data.
    pub async fn list_due(
        &self,
        now_ms: u64,
        limit: u32,
    ) -> Result<Vec<ReconciliationRecord>, StorageError> {
        if limit == 0 || limit > 1_000 {
            return Err(StorageError::InvalidConfiguration);
        }
        let rows = sqlx::query(
            "SELECT id, operation_id, payment_hash, reason, status, attempts,
                    first_seen_at_ms, updated_at_ms, next_attempt_at_ms,
                    resolved_at_ms, last_error_json
             FROM reconciliation_items
             WHERE status = 'pending' AND (next_attempt_at_ms IS NULL OR next_attempt_at_ms <= ?)
             ORDER BY COALESCE(next_attempt_at_ms, first_seen_at_ms), id LIMIT ?",
        )
        .bind(to_i64(now_ms)?)
        .bind(i64::from(limit))
        .fetch_all(&self.storage.pool)
        .await
        .map_err(map_database_error)?;
        rows.iter().map(decode_reconciliation).collect()
    }

    /// Records one completed attempt with its next schedule and safe error.
    ///
    /// # Errors
    ///
    /// Returns a sanitized error when the item changed concurrently.
    pub async fn record_attempt(
        &self,
        id: &str,
        at_ms: u64,
        next_attempt_at_ms: Option<u64>,
        error: Option<&GatewayError>,
    ) -> Result<(), StorageError> {
        let error = error
            .map(serde_json::to_string)
            .transpose()
            .map_err(|_| StorageError::InvalidData)?;
        let result = sqlx::query(
            "UPDATE reconciliation_items SET attempts = attempts + 1,
                    updated_at_ms = ?, next_attempt_at_ms = ?, last_error_json = ?
             WHERE id = ? AND status = 'pending' AND attempts < 4294967295
                   AND updated_at_ms <= ?",
        )
        .bind(to_i64(at_ms)?)
        .bind(next_attempt_at_ms.map(to_i64).transpose()?)
        .bind(error)
        .bind(id)
        .bind(to_i64(at_ms)?)
        .execute(&self.storage.pool)
        .await
        .map_err(map_database_error)?;
        if result.rows_affected() == 1 {
            Ok(())
        } else {
            Err(StorageError::StateConflict)
        }
    }

    /// Marks an item resolved without deleting its audit history.
    ///
    /// # Errors
    ///
    /// Returns a sanitized error when the item changed concurrently.
    pub async fn resolve(&self, id: &str, at_ms: u64) -> Result<(), StorageError> {
        let result = sqlx::query(
            "UPDATE reconciliation_items SET status = 'resolved', updated_at_ms = ?,
                    resolved_at_ms = ?, next_attempt_at_ms = NULL
             WHERE id = ? AND status = 'pending' AND updated_at_ms <= ?",
        )
        .bind(to_i64(at_ms)?)
        .bind(to_i64(at_ms)?)
        .bind(id)
        .bind(to_i64(at_ms)?)
        .execute(&self.storage.pool)
        .await
        .map_err(map_database_error)?;
        if result.rows_affected() == 1 {
            Ok(())
        } else {
            Err(StorageError::StateConflict)
        }
    }
}

/// Last-known backend compatibility repository.
#[derive(Clone, Copy, Debug)]
pub struct BackendCompatibilityRepository<'a> {
    storage: &'a SqliteStorage,
}

impl BackendCompatibilityRepository<'_> {
    /// Inserts or replaces a complete compatibility observation.
    ///
    /// # Errors
    ///
    /// Returns a sanitized error for invalid data or database failure.
    pub async fn put(&self, record: &BackendCompatibilityRecord) -> Result<(), StorageError> {
        validate_compatibility(record)?;
        let capabilities =
            serde_json::to_string(&record.capabilities).map_err(|_| StorageError::InvalidData)?;
        sqlx::query(
            "INSERT INTO backend_compatibility_state (
                backend_id, backend_kind, upstream_version, network,
                capabilities_json, checked_at_ms, expires_at_ms
             ) VALUES (?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(backend_id) DO UPDATE SET
                backend_kind = excluded.backend_kind,
                upstream_version = excluded.upstream_version,
                network = excluded.network,
                capabilities_json = excluded.capabilities_json,
                checked_at_ms = excluded.checked_at_ms,
                expires_at_ms = excluded.expires_at_ms
             WHERE excluded.checked_at_ms >= backend_compatibility_state.checked_at_ms",
        )
        .bind(&record.backend_id)
        .bind(&record.backend_kind)
        .bind(&record.upstream_version)
        .bind(network_to_str(record.network)?)
        .bind(capabilities)
        .bind(to_i64(record.checked_at_ms)?)
        .bind(to_i64(record.expires_at_ms)?)
        .execute(&self.storage.pool)
        .await
        .map_err(map_database_error)?;
        Ok(())
    }

    /// Gets a compatibility observation by configured backend identity.
    ///
    /// # Errors
    ///
    /// Returns a sanitized error when the record is absent or invalid.
    pub async fn get(&self, backend_id: &str) -> Result<BackendCompatibilityRecord, StorageError> {
        let row = sqlx::query(
            "SELECT backend_id, backend_kind, upstream_version, network,
                    capabilities_json, checked_at_ms, expires_at_ms
             FROM backend_compatibility_state WHERE backend_id = ?",
        )
        .bind(backend_id)
        .fetch_optional(&self.storage.pool)
        .await
        .map_err(map_database_error)?
        .ok_or(StorageError::NotFound)?;
        Ok(BackendCompatibilityRecord {
            backend_id: row
                .try_get("backend_id")
                .map_err(|_| StorageError::InvalidData)?,
            backend_kind: row
                .try_get("backend_kind")
                .map_err(|_| StorageError::InvalidData)?,
            upstream_version: row
                .try_get("upstream_version")
                .map_err(|_| StorageError::InvalidData)?,
            network: parse_network(
                row.try_get("network")
                    .map_err(|_| StorageError::InvalidData)?,
            )?,
            capabilities: serde_json::from_str(
                row.try_get("capabilities_json")
                    .map_err(|_| StorageError::InvalidData)?,
            )
            .map_err(|_| StorageError::InvalidData)?,
            checked_at_ms: get_u64(&row, "checked_at_ms")?,
            expires_at_ms: get_u64(&row, "expires_at_ms")?,
        })
    }
}

const OPERATION_SELECT: &str =
    "SELECT operation_id, idempotency_id, correlation_id, caller_id, operation,
            state, created_at_ms, updated_at_ms, dispatched_at_ms, completed_at_ms,
            result_reference, error_json
     FROM operation_journal WHERE operation_id = ?";

async fn fetch_operation(
    transaction: &mut Transaction<'_, Sqlite>,
    operation_id: &str,
) -> Result<StoredOperation, StorageError> {
    let row = sqlx::query(OPERATION_SELECT)
        .bind(operation_id)
        .fetch_optional(&mut **transaction)
        .await
        .map_err(map_database_error)?
        .ok_or(StorageError::NotFound)?;
    decode_operation(&row)
}

async fn fetch_operation_by_idempotency(
    transaction: &mut Transaction<'_, Sqlite>,
    idempotency_id: i64,
) -> Result<StoredOperation, StorageError> {
    let row = sqlx::query(
        "SELECT operation_id, idempotency_id, correlation_id, caller_id, operation,
                state, created_at_ms, updated_at_ms, dispatched_at_ms, completed_at_ms,
                result_reference, error_json
         FROM operation_journal WHERE idempotency_id = ?",
    )
    .bind(idempotency_id)
    .fetch_optional(&mut **transaction)
    .await
    .map_err(map_database_error)?
    .ok_or(StorageError::NotFound)?;
    decode_operation(&row)
}

async fn fetch_idempotency_by_identity(
    transaction: &mut Transaction<'_, Sqlite>,
    caller_id: &str,
    operation: &str,
    key_hash: &[u8; 32],
) -> Result<StoredIdempotencyRecord, StorageError> {
    let row = sqlx::query(
        "SELECT id, caller_id, operation, key_hash, request_digest, state,
                created_at_ms, updated_at_ms, expires_at_ms, result_reference
         FROM idempotency_records
         WHERE caller_id = ? AND operation = ? AND key_hash = ?",
    )
    .bind(caller_id)
    .bind(operation)
    .bind(key_hash.as_slice())
    .fetch_optional(&mut **transaction)
    .await
    .map_err(map_database_error)?
    .ok_or(StorageError::NotFound)?;
    decode_idempotency(&row)
}

fn decode_idempotency(
    row: &sqlx::sqlite::SqliteRow,
) -> Result<StoredIdempotencyRecord, StorageError> {
    Ok(StoredIdempotencyRecord {
        id: row.try_get("id").map_err(|_| StorageError::InvalidData)?,
        caller_id: row
            .try_get("caller_id")
            .map_err(|_| StorageError::InvalidData)?,
        operation: parse_operation(
            row.try_get("operation")
                .map_err(|_| StorageError::InvalidData)?,
        )?,
        key_hash: get_digest(row, "key_hash")?,
        request_digest: get_digest(row, "request_digest")?,
        state: parse_state(
            row.try_get("state")
                .map_err(|_| StorageError::InvalidData)?,
        )?,
        created_at_ms: get_u64(row, "created_at_ms")?,
        updated_at_ms: get_u64(row, "updated_at_ms")?,
        expires_at_ms: get_u64(row, "expires_at_ms")?,
        result_reference: row
            .try_get("result_reference")
            .map_err(|_| StorageError::InvalidData)?,
    })
}

fn decode_operation(row: &sqlx::sqlite::SqliteRow) -> Result<StoredOperation, StorageError> {
    let error_json: Option<String> = row
        .try_get("error_json")
        .map_err(|_| StorageError::InvalidData)?;
    Ok(StoredOperation {
        operation_id: row
            .try_get("operation_id")
            .map_err(|_| StorageError::InvalidData)?,
        idempotency_id: row
            .try_get("idempotency_id")
            .map_err(|_| StorageError::InvalidData)?,
        correlation_id: row
            .try_get("correlation_id")
            .map_err(|_| StorageError::InvalidData)?,
        caller_id: row
            .try_get("caller_id")
            .map_err(|_| StorageError::InvalidData)?,
        operation: parse_operation(
            row.try_get("operation")
                .map_err(|_| StorageError::InvalidData)?,
        )?,
        state: parse_state(
            row.try_get("state")
                .map_err(|_| StorageError::InvalidData)?,
        )?,
        created_at_ms: get_u64(row, "created_at_ms")?,
        updated_at_ms: get_u64(row, "updated_at_ms")?,
        dispatched_at_ms: get_optional_u64(row, "dispatched_at_ms")?,
        completed_at_ms: get_optional_u64(row, "completed_at_ms")?,
        result_reference: row
            .try_get("result_reference")
            .map_err(|_| StorageError::InvalidData)?,
        error: error_json
            .map(|value| serde_json::from_str(&value).map_err(|_| StorageError::InvalidData))
            .transpose()?,
    })
}

fn decode_reconciliation(
    row: &sqlx::sqlite::SqliteRow,
) -> Result<ReconciliationRecord, StorageError> {
    let payment_hash: Option<Vec<u8>> = row
        .try_get("payment_hash")
        .map_err(|_| StorageError::InvalidData)?;
    let last_error_json: Option<String> = row
        .try_get("last_error_json")
        .map_err(|_| StorageError::InvalidData)?;
    let attempts: i64 = row
        .try_get("attempts")
        .map_err(|_| StorageError::InvalidData)?;
    Ok(ReconciliationRecord {
        id: row.try_get("id").map_err(|_| StorageError::InvalidData)?,
        operation_id: row
            .try_get("operation_id")
            .map_err(|_| StorageError::InvalidData)?,
        payment_hash: payment_hash
            .map(|bytes| PaymentHash::from_bytes(&bytes).map_err(|_| StorageError::InvalidData))
            .transpose()?,
        reason: parse_reason(
            row.try_get("reason")
                .map_err(|_| StorageError::InvalidData)?,
        )?,
        status: parse_reconciliation_status(
            row.try_get("status")
                .map_err(|_| StorageError::InvalidData)?,
        )?,
        attempts: u32::try_from(attempts).map_err(|_| StorageError::InvalidData)?,
        first_seen_at_ms: get_u64(row, "first_seen_at_ms")?,
        updated_at_ms: get_u64(row, "updated_at_ms")?,
        next_attempt_at_ms: get_optional_u64(row, "next_attempt_at_ms")?,
        resolved_at_ms: get_optional_u64(row, "resolved_at_ms")?,
        last_error: last_error_json
            .map(|value| serde_json::from_str(&value).map_err(|_| StorageError::InvalidData))
            .transpose()?,
    })
}

fn validate_reservation(reservation: &OperationReservation<'_>) -> Result<(), StorageError> {
    let metadata = reservation.metadata;
    if !valid_text(&metadata.operation_id, 255)
        || !valid_text(&metadata.correlation_id, 255)
        || !valid_text(&metadata.caller_id, 255)
        || reservation.expires_at_ms < metadata.started_at_ms
    {
        return Err(StorageError::InvalidConfiguration);
    }
    Ok(())
}

fn validate_reconciliation(item: &ReconciliationRecord) -> Result<(), StorageError> {
    if !valid_text(&item.id, 255)
        || item.updated_at_ms < item.first_seen_at_ms
        || item.resolved_at_ms.is_some() != (item.status == ReconciliationStatus::Resolved)
    {
        return Err(StorageError::InvalidConfiguration);
    }
    Ok(())
}

fn validate_compatibility(record: &BackendCompatibilityRecord) -> Result<(), StorageError> {
    if !valid_text(&record.backend_id, 255)
        || !valid_text(&record.backend_kind, 64)
        || record.expires_at_ms < record.checked_at_ms
    {
        return Err(StorageError::InvalidConfiguration);
    }
    Ok(())
}

fn valid_text(value: &str, max: usize) -> bool {
    !value.is_empty() && value.len() <= max
}

const fn valid_transition(from: IdempotencyState, to: IdempotencyState) -> bool {
    matches!(
        (from, to),
        (
            IdempotencyState::Reserved,
            IdempotencyState::Dispatched | IdempotencyState::FailedBeforeDispatch
        ) | (
            IdempotencyState::Dispatched,
            IdempotencyState::OutcomeUnknown | IdempotencyState::Completed
        ) | (
            IdempotencyState::OutcomeUnknown,
            IdempotencyState::Completed
        ) | (
            IdempotencyState::Completed | IdempotencyState::FailedBeforeDispatch,
            IdempotencyState::Expired
        )
    )
}

fn operation_to_str(value: OperationKind) -> Result<&'static str, StorageError> {
    match value {
        OperationKind::SendPayment => Ok("send_payment"),
        OperationKind::OpenChannel => Ok("open_channel"),
        OperationKind::CloseChannel => Ok("close_channel"),
        OperationKind::ForceCloseChannel => Ok("force_close_channel"),
        OperationKind::MutateLiquidity => Ok("mutate_liquidity"),
        _ => Err(StorageError::InvalidData),
    }
}

fn parse_operation(value: &str) -> Result<OperationKind, StorageError> {
    match value {
        "send_payment" => Ok(OperationKind::SendPayment),
        "open_channel" => Ok(OperationKind::OpenChannel),
        "close_channel" => Ok(OperationKind::CloseChannel),
        "force_close_channel" => Ok(OperationKind::ForceCloseChannel),
        "mutate_liquidity" => Ok(OperationKind::MutateLiquidity),
        _ => Err(StorageError::InvalidData),
    }
}

fn state_to_str(value: IdempotencyState) -> Result<&'static str, StorageError> {
    match value {
        IdempotencyState::Reserved => Ok("reserved"),
        IdempotencyState::Dispatched => Ok("dispatched"),
        IdempotencyState::OutcomeUnknown => Ok("outcome_unknown"),
        IdempotencyState::Completed => Ok("completed"),
        IdempotencyState::FailedBeforeDispatch => Ok("failed_before_dispatch"),
        IdempotencyState::Expired => Ok("expired"),
        _ => Err(StorageError::InvalidData),
    }
}

fn parse_state(value: &str) -> Result<IdempotencyState, StorageError> {
    match value {
        "reserved" => Ok(IdempotencyState::Reserved),
        "dispatched" => Ok(IdempotencyState::Dispatched),
        "outcome_unknown" => Ok(IdempotencyState::OutcomeUnknown),
        "completed" => Ok(IdempotencyState::Completed),
        "failed_before_dispatch" => Ok(IdempotencyState::FailedBeforeDispatch),
        "expired" => Ok(IdempotencyState::Expired),
        _ => Err(StorageError::InvalidData),
    }
}

fn reason_to_str(value: ReconciliationReason) -> Result<&'static str, StorageError> {
    match value {
        ReconciliationReason::UnknownOutcome => Ok("unknown_outcome"),
        ReconciliationReason::EventGap => Ok("event_gap"),
        ReconciliationReason::ConflictingObservation => Ok("conflicting_observation"),
        ReconciliationReason::RestartRecovery => Ok("restart_recovery"),
        _ => Err(StorageError::InvalidData),
    }
}

fn parse_reason(value: &str) -> Result<ReconciliationReason, StorageError> {
    match value {
        "unknown_outcome" => Ok(ReconciliationReason::UnknownOutcome),
        "event_gap" => Ok(ReconciliationReason::EventGap),
        "conflicting_observation" => Ok(ReconciliationReason::ConflictingObservation),
        "restart_recovery" => Ok(ReconciliationReason::RestartRecovery),
        _ => Err(StorageError::InvalidData),
    }
}

const fn reconciliation_status_to_str(value: ReconciliationStatus) -> &'static str {
    match value {
        ReconciliationStatus::Pending => "pending",
        ReconciliationStatus::Resolved => "resolved",
    }
}

fn parse_reconciliation_status(value: &str) -> Result<ReconciliationStatus, StorageError> {
    match value {
        "pending" => Ok(ReconciliationStatus::Pending),
        "resolved" => Ok(ReconciliationStatus::Resolved),
        _ => Err(StorageError::InvalidData),
    }
}

fn network_to_str(value: Network) -> Result<&'static str, StorageError> {
    match value {
        Network::Mainnet => Ok("mainnet"),
        Network::Testnet => Ok("testnet"),
        Network::Signet => Ok("signet"),
        Network::Regtest => Ok("regtest"),
        _ => Err(StorageError::InvalidData),
    }
}

fn parse_network(value: &str) -> Result<Network, StorageError> {
    match value {
        "mainnet" => Ok(Network::Mainnet),
        "testnet" => Ok(Network::Testnet),
        "signet" => Ok(Network::Signet),
        "regtest" => Ok(Network::Regtest),
        _ => Err(StorageError::InvalidData),
    }
}

fn get_digest(row: &sqlx::sqlite::SqliteRow, column: &str) -> Result<[u8; 32], StorageError> {
    let bytes: Vec<u8> = row.try_get(column).map_err(|_| StorageError::InvalidData)?;
    bytes.try_into().map_err(|_| StorageError::InvalidData)
}

fn get_u64(row: &sqlx::sqlite::SqliteRow, column: &str) -> Result<u64, StorageError> {
    let value: i64 = row.try_get(column).map_err(|_| StorageError::InvalidData)?;
    u64::try_from(value).map_err(|_| StorageError::InvalidData)
}

fn get_optional_u64(
    row: &sqlx::sqlite::SqliteRow,
    column: &str,
) -> Result<Option<u64>, StorageError> {
    let value: Option<i64> = row.try_get(column).map_err(|_| StorageError::InvalidData)?;
    value
        .map(|number| u64::try_from(number).map_err(|_| StorageError::InvalidData))
        .transpose()
}

fn to_i64(value: u64) -> Result<i64, StorageError> {
    i64::try_from(value).map_err(|_| StorageError::InvalidConfiguration)
}

fn map_integrity_error(error: sqlx::Error) -> StorageError {
    match map_database_error(error) {
        StorageError::ReadOnly => StorageError::ReadOnly,
        StorageError::Busy => StorageError::Busy,
        _ => StorageError::Integrity,
    }
}

fn map_database_error(error: sqlx::Error) -> StorageError {
    let code = error
        .as_database_error()
        .and_then(sqlx::error::DatabaseError::code)
        .map(std::borrow::Cow::into_owned);
    drop(error);
    match code.as_deref() {
        Some("5" | "6" | "261" | "262") => StorageError::Busy,
        Some("8" | "1032" | "1544") => StorageError::ReadOnly,
        Some("11" | "26") => StorageError::Integrity,
        _ => StorageError::Database,
    }
}
