//! Gateway-owned durable operational state.
//!
//! The Phase 4 storage boundary owns gateway metadata only. It never stores
//! LDK wallet, channel, seed, certificate, or API-key material.

mod migrations;

use rusqlite::{Connection, OpenFlags};
use std::path::Path;
use thiserror::Error;

/// `SQLite` storage configured for durable gateway operational state.
pub struct GatewayStorage {
    connection: Connection,
}

impl GatewayStorage {
    /// Opens a database, applies gateway-owned migrations atomically, and
    /// verifies its `SQLite` integrity before exposing it to callers.
    ///
    /// # Errors
    ///
    /// Returns [`StorageError`] if the database cannot be opened, migrated, or
    /// passes neither integrity nor schema checks.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StorageError> {
        let mut connection = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE,
        )?;
        configure_connection(&connection)?;
        migrate(&mut connection)?;
        verify_integrity(&connection)?;
        Ok(Self { connection })
    }

    /// Returns the applied gateway schema version.
    ///
    /// # Errors
    ///
    /// Returns [`StorageError`] when the schema metadata cannot be read.
    pub fn schema_version(&self) -> Result<usize, StorageError> {
        let count = self.connection.query_row(
            "SELECT COUNT(*) FROM gateway_schema_migrations",
            [],
            |row| row.get::<_, i64>(0),
        )?;
        usize::try_from(count).map_err(|_| StorageError::InvalidSchema)
    }
}

fn configure_connection(connection: &Connection) -> Result<(), StorageError> {
    connection.busy_timeout(std::time::Duration::from_secs(5))?;
    connection.execute_batch(
        "PRAGMA foreign_keys = ON;
         PRAGMA journal_mode = WAL;
         PRAGMA synchronous = FULL;",
    )?;
    Ok(())
}

fn migrate(connection: &mut Connection) -> Result<(), StorageError> {
    connection.execute_batch(
        "CREATE TABLE IF NOT EXISTS gateway_schema_migrations (
            version TEXT PRIMARY KEY,
            applied_at_ms INTEGER NOT NULL
        );",
    )?;
    let transaction = connection.transaction()?;
    for (version, sql) in migrations::MIGRATIONS {
        let is_applied = transaction.query_row(
            "SELECT EXISTS(SELECT 1 FROM gateway_schema_migrations WHERE version = ?1)",
            [version],
            |row| row.get::<_, bool>(0),
        )?;
        if !is_applied {
            transaction.execute_batch(sql)?;
            transaction.execute(
                "INSERT INTO gateway_schema_migrations (version, applied_at_ms) VALUES (?1, unixepoch('subsec') * 1000)",
                [version],
            )?;
        }
    }
    transaction.commit()?;
    Ok(())
}

fn verify_integrity(connection: &Connection) -> Result<(), StorageError> {
    let integrity: String = connection.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    if integrity != "ok" {
        return Err(StorageError::IntegrityCheckFailed);
    }
    let expected =
        i64::try_from(migrations::MIGRATIONS.len()).map_err(|_| StorageError::InvalidSchema)?;
    let applied = connection.query_row(
        "SELECT COUNT(*) FROM gateway_schema_migrations",
        [],
        |row| row.get::<_, i64>(0),
    )?;
    if applied != expected {
        return Err(StorageError::InvalidSchema);
    }
    Ok(())
}

/// Durable storage startup failure.
#[derive(Debug, Error)]
pub enum StorageError {
    /// `SQLite` could not open, lock, migrate, or query the database.
    #[error("gateway storage is unavailable")]
    Sqlite(#[from] rusqlite::Error),
    /// `SQLite` reported a corrupted or inconsistent database.
    #[error("gateway storage integrity check failed")]
    IntegrityCheckFailed,
    /// Migration metadata does not match the gateway's known schema.
    #[error("gateway storage schema is invalid")]
    InvalidSchema,
}

#[cfg(test)]
mod tests {
    use super::GatewayStorage;

    #[test]
    fn migrates_an_empty_database() {
        let directory = tempfile::tempdir();
        assert!(directory.is_ok());
        if let Ok(directory) = directory {
            let storage = GatewayStorage::open(directory.path().join("gateway.sqlite"));
            assert!(storage.is_ok());
            if let Ok(storage) = storage {
                assert!(matches!(storage.schema_version(), Ok(1)));
            }
        }
    }

    #[test]
    fn migration_replay_is_safe() {
        let directory = tempfile::tempdir();
        assert!(directory.is_ok());
        if let Ok(directory) = directory {
            let path = directory.path().join("gateway.sqlite");
            assert!(GatewayStorage::open(&path).is_ok());
            let reopened = GatewayStorage::open(&path);
            assert!(reopened.is_ok());
            if let Ok(storage) = reopened {
                assert!(matches!(storage.schema_version(), Ok(1)));
            }
        }
    }
}
