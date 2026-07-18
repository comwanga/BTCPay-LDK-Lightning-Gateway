//! Phase 4 `SQLite` persistence acceptance tests.

use gateway_domain::{
    CapabilitySet, GatewayError, IdempotencyKey, IdempotencyState, Network, OperationKind,
    OperationMetadata, ReconciliationReason,
};
use gateway_storage::{
    BackendCompatibilityRecord, OperationReservation, OperationTransition, ReconciliationRecord,
    ReconciliationStatus, ReservationOutcome, SqliteStorage, StorageError, StorageOptions,
};
use sqlx_core::{connection::Connection, executor::Executor};
use sqlx_sqlite::SqliteConnection;
use std::{path::Path, time::Duration};
use tempfile::TempDir;

fn options(path: &Path) -> StorageOptions {
    let mut options = StorageOptions::new(path);
    options.busy_timeout = Duration::from_millis(100);
    options
}

fn metadata(operation_id: &str) -> OperationMetadata {
    OperationMetadata {
        operation_id: operation_id.to_owned(),
        correlation_id: format!("correlation-{operation_id}"),
        caller_id: "store-42".to_owned(),
        started_at_ms: 1_000,
        idempotency_key_hash: None,
    }
}

async fn reserve(
    storage: &SqliteStorage,
    operation_id: &str,
    key_value: &str,
    digest: [u8; 32],
) -> Result<ReservationOutcome, StorageError> {
    let metadata = metadata(operation_id);
    let key = IdempotencyKey::new(key_value).map_err(|_| StorageError::InvalidConfiguration)?;
    storage
        .idempotency()
        .reserve_operation(OperationReservation {
            metadata: &metadata,
            operation: OperationKind::SendPayment,
            key: &key,
            request_digest: digest,
            expires_at_ms: 10_000,
        })
        .await
}

#[tokio::test]
async fn migrates_empty_database_and_replays_safely() {
    let directory = TempDir::new();
    assert!(directory.is_ok());
    let Ok(directory) = directory else { return };
    let path = directory.path().join("gateway.sqlite3");

    let first = SqliteStorage::open(options(&path)).await;
    assert!(first.is_ok());
    if let Ok(storage) = first {
        storage.close().await;
    }
    let second = SqliteStorage::open(options(&path)).await;
    assert!(second.is_ok());
    if let Ok(storage) = second {
        assert!(storage.verify_integrity().await.is_ok());
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_identical_requests_create_one_operation() {
    let directory = TempDir::new();
    assert!(directory.is_ok());
    let Ok(directory) = directory else { return };
    let path = directory.path().join("gateway.sqlite3");
    let storage = SqliteStorage::open(StorageOptions::new(&path)).await;
    assert!(storage.is_ok());
    let Ok(storage) = storage else { return };

    let mut tasks = Vec::new();
    for index in 0..16 {
        let storage = storage.clone();
        tasks.push(tokio::spawn(async move {
            reserve(&storage, &format!("candidate-{index}"), "same-key", [7; 32]).await
        }));
    }
    let mut created = 0;
    let mut existing = 0;
    let mut stable_operation_id = None;
    for task in tasks {
        let result = task.await;
        assert!(result.is_ok());
        let Ok(result) = result else { continue };
        assert!(result.is_ok());
        let Ok(outcome) = result else { continue };
        let operation = match outcome {
            ReservationOutcome::Created(operation) => {
                created += 1;
                operation
            }
            ReservationOutcome::Existing(operation) => {
                existing += 1;
                operation
            }
        };
        if let Some(expected) = &stable_operation_id {
            assert_eq!(expected, &operation.operation_id);
        } else {
            stable_operation_id = Some(operation.operation_id);
        }
    }
    assert_eq!(created, 1);
    assert_eq!(existing, 15);
}

#[tokio::test]
async fn conflicting_body_is_rejected_without_a_second_journal_entry() {
    let directory = TempDir::new();
    assert!(directory.is_ok());
    let Ok(directory) = directory else { return };
    let path = directory.path().join("gateway.sqlite3");
    let storage = SqliteStorage::open(options(&path)).await;
    assert!(storage.is_ok());
    let Ok(storage) = storage else { return };

    assert!(
        reserve(&storage, "operation-a", "checkout", [1; 32])
            .await
            .is_ok()
    );
    assert_eq!(
        reserve(&storage, "operation-b", "checkout", [2; 32]).await,
        Err(StorageError::IdempotencyConflict)
    );
    assert_eq!(
        storage.operations().get("operation-b").await,
        Err(StorageError::NotFound)
    );
}

#[tokio::test]
async fn state_transition_is_atomic_across_restart() {
    let directory = TempDir::new();
    assert!(directory.is_ok());
    let Ok(directory) = directory else { return };
    let path = directory.path().join("gateway.sqlite3");
    let storage = SqliteStorage::open(options(&path)).await;
    assert!(storage.is_ok());
    let Ok(storage) = storage else { return };
    assert!(
        reserve(&storage, "payment-1", "checkout", [3; 32])
            .await
            .is_ok()
    );

    let transitioned = storage
        .operations()
        .transition(OperationTransition {
            operation_id: "payment-1",
            expected: IdempotencyState::Reserved,
            next: IdempotencyState::Dispatched,
            at_ms: 1_100,
            result_reference: None,
            error: None,
        })
        .await;
    assert!(transitioned.is_ok());
    storage.close().await;

    let reopened = SqliteStorage::open(options(&path)).await;
    assert!(reopened.is_ok());
    let Ok(reopened) = reopened else { return };
    let operation = reopened.operations().get("payment-1").await;
    assert!(matches!(operation, Ok(value) if value.state == IdempotencyState::Dispatched));
    let key = IdempotencyKey::new("checkout");
    assert!(key.is_ok());
    if let Ok(key) = key {
        let record = reopened
            .idempotency()
            .get("store-42", OperationKind::SendPayment, &key)
            .await;
        assert!(matches!(record, Ok(value) if value.state == IdempotencyState::Dispatched));
    }
}

#[tokio::test]
async fn rejects_corrupted_schema_without_modifying_it() {
    let directory = TempDir::new();
    assert!(directory.is_ok());
    let Ok(directory) = directory else { return };
    let path = directory.path().join("gateway.sqlite3");
    let connection =
        SqliteConnection::connect(&format!("sqlite://{}?mode=rwc", path.display())).await;
    assert!(connection.is_ok());
    if let Ok(mut connection) = connection {
        assert!(
            connection
                .execute("CREATE TABLE idempotency_records (wrong_column TEXT)")
                .await
                .is_ok()
        );
        assert!(connection.close().await.is_ok());
    }
    assert!(matches!(
        SqliteStorage::open(options(&path)).await,
        Err(StorageError::Migration)
    ));
}

#[cfg(unix)]
#[tokio::test]
async fn reports_read_only_database() {
    use std::fs::Permissions;
    use std::os::unix::fs::PermissionsExt;

    let directory = TempDir::new();
    assert!(directory.is_ok());
    let Ok(directory) = directory else { return };
    let path = directory.path().join("gateway.sqlite3");
    let storage = SqliteStorage::open(options(&path)).await;
    assert!(storage.is_ok());
    if let Ok(storage) = storage {
        storage.close().await;
    }
    for suffix in ["-wal", "-shm"] {
        let mut sidecar = path.as_os_str().to_os_string();
        sidecar.push(suffix);
        let sidecar = std::path::PathBuf::from(sidecar);
        if sidecar.exists() {
            assert!(std::fs::remove_file(sidecar).is_ok());
        }
    }
    assert!(std::fs::set_permissions(&path, Permissions::from_mode(0o444)).is_ok());
    assert!(std::fs::set_permissions(directory.path(), Permissions::from_mode(0o555)).is_ok());
    let result = SqliteStorage::open(options(&path)).await;
    assert!(matches!(
        result,
        Err(StorageError::ReadOnly | StorageError::Migration)
    ));
    assert!(std::fs::set_permissions(directory.path(), Permissions::from_mode(0o755)).is_ok());
    assert!(std::fs::set_permissions(&path, Permissions::from_mode(0o644)).is_ok());
}

#[tokio::test]
async fn reports_database_lock_after_bounded_wait() {
    let directory = TempDir::new();
    assert!(directory.is_ok());
    let Ok(directory) = directory else { return };
    let path = directory.path().join("gateway.sqlite3");
    let storage = SqliteStorage::open(options(&path)).await;
    assert!(storage.is_ok());
    let Ok(storage) = storage else { return };
    let mut lock = SqliteConnection::connect(&format!("sqlite://{}", path.display())).await;
    assert!(lock.is_ok());
    let Ok(ref mut lock) = lock else { return };
    assert!(lock.execute("BEGIN IMMEDIATE").await.is_ok());

    assert_eq!(
        reserve(&storage, "locked", "locked-key", [4; 32]).await,
        Err(StorageError::Busy)
    );
    assert!(lock.execute("ROLLBACK").await.is_ok());
}

#[tokio::test]
async fn repositories_round_trip_and_retention_preserves_unresolved_work() {
    let directory = TempDir::new();
    assert!(directory.is_ok());
    let Ok(directory) = directory else { return };
    let path = directory.path().join("gateway.sqlite3");
    let storage = SqliteStorage::open(options(&path)).await;
    assert!(storage.is_ok());
    let Ok(storage) = storage else { return };

    let pending = ReconciliationRecord {
        id: "reconcile-1".to_owned(),
        operation_id: None,
        payment_hash: None,
        reason: ReconciliationReason::RestartRecovery,
        status: ReconciliationStatus::Pending,
        attempts: 0,
        first_seen_at_ms: 1_000,
        updated_at_ms: 1_000,
        next_attempt_at_ms: None,
        resolved_at_ms: None,
        last_error: Some(GatewayError::new(
            gateway_domain::ErrorCategory::BackendUnavailable,
            "backend unavailable",
        )),
    };
    assert_eq!(storage.reconciliation().enqueue(&pending).await, Ok(true));
    assert_eq!(storage.reconciliation().enqueue(&pending).await, Ok(false));
    let due = storage.reconciliation().list_due(2_000, 10).await;
    assert!(matches!(due, Ok(values) if values == vec![pending]));

    let compatibility = BackendCompatibilityRecord {
        backend_id: "primary-ldk".to_owned(),
        backend_kind: "ldk-server".to_owned(),
        upstream_version: Some("0e4434d7".to_owned()),
        network: Network::Regtest,
        capabilities: CapabilitySet::default(),
        checked_at_ms: 1_000,
        expires_at_ms: 1_500,
    };
    assert!(storage.compatibility().put(&compatibility).await.is_ok());
    assert_eq!(
        storage.compatibility().get("primary-ldk").await,
        Ok(compatibility)
    );
    let retained = storage.apply_retention(2_000, 1_000).await;
    assert!(matches!(retained, Ok(value) if value.compatibility_deleted == 1));
    let due = storage.reconciliation().list_due(2_000, 10).await;
    assert!(matches!(due, Ok(values) if values.len() == 1));
}
