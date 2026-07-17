//! Versioned gateway-owned SQLite schema migrations.

pub(super) const MIGRATIONS: &[(&str, &str)] = &[("0001_initial", INITIAL_SCHEMA)];

const INITIAL_SCHEMA: &str = r#"
CREATE TABLE idempotency_records (
    caller_id TEXT NOT NULL,
    operation_kind TEXT NOT NULL,
    idempotency_key TEXT NOT NULL,
    request_digest BLOB NOT NULL CHECK (length(request_digest) = 32),
    state TEXT NOT NULL,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    result_reference TEXT,
    expires_at_ms INTEGER,
    PRIMARY KEY (caller_id, operation_kind, idempotency_key)
);

CREATE TABLE operation_journal (
    operation_id TEXT PRIMARY KEY,
    correlation_id TEXT NOT NULL,
    caller_id TEXT NOT NULL,
    operation_kind TEXT NOT NULL,
    idempotency_key_hash BLOB CHECK (idempotency_key_hash IS NULL OR length(idempotency_key_hash) = 32),
    state TEXT NOT NULL,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    detail_reference TEXT
);

CREATE TABLE reconciliation_items (
    id TEXT PRIMARY KEY,
    payment_hash BLOB CHECK (payment_hash IS NULL OR length(payment_hash) = 32),
    reason TEXT NOT NULL,
    attempts INTEGER NOT NULL CHECK (attempts >= 0),
    first_seen_at_ms INTEGER NOT NULL,
    next_attempt_at_ms INTEGER,
    last_error_category TEXT,
    last_error_message TEXT
);

CREATE TABLE backend_compatibility_state (
    backend_id TEXT PRIMARY KEY,
    endpoint_authority TEXT NOT NULL,
    expected_network TEXT NOT NULL,
    observed_network TEXT,
    upstream_revision TEXT NOT NULL,
    schema_fingerprint BLOB,
    checked_at_ms INTEGER NOT NULL,
    compatible INTEGER NOT NULL CHECK (compatible IN (0, 1)),
    detail TEXT
);

CREATE INDEX reconciliation_items_due
    ON reconciliation_items (next_attempt_at_ms);
CREATE INDEX operation_journal_correlation
    ON operation_journal (correlation_id);
"#;
