CREATE TABLE idempotency_records (
    id INTEGER PRIMARY KEY,
    caller_id TEXT NOT NULL CHECK (length(caller_id) BETWEEN 1 AND 255),
    operation TEXT NOT NULL CHECK (operation IN (
        'send_payment', 'open_channel', 'close_channel',
        'force_close_channel', 'mutate_liquidity'
    )),
    key_hash BLOB NOT NULL CHECK (length(key_hash) = 32),
    request_digest BLOB NOT NULL CHECK (length(request_digest) = 32),
    state TEXT NOT NULL CHECK (state IN (
        'reserved', 'dispatched', 'outcome_unknown', 'completed',
        'failed_before_dispatch', 'expired'
    )),
    created_at_ms INTEGER NOT NULL CHECK (created_at_ms >= 0),
    updated_at_ms INTEGER NOT NULL CHECK (updated_at_ms >= created_at_ms),
    expires_at_ms INTEGER NOT NULL CHECK (expires_at_ms >= created_at_ms),
    result_reference TEXT,
    UNIQUE (caller_id, operation, key_hash),
    UNIQUE (id, caller_id, operation)
) STRICT;

CREATE INDEX idempotency_records_expiry_idx
    ON idempotency_records (expires_at_ms, state);

CREATE TABLE operation_journal (
    operation_id TEXT PRIMARY KEY CHECK (length(operation_id) BETWEEN 1 AND 255),
    idempotency_id INTEGER NOT NULL UNIQUE
        REFERENCES idempotency_records(id) ON DELETE RESTRICT,
    correlation_id TEXT NOT NULL CHECK (length(correlation_id) BETWEEN 1 AND 255),
    caller_id TEXT NOT NULL CHECK (length(caller_id) BETWEEN 1 AND 255),
    operation TEXT NOT NULL CHECK (operation IN (
        'send_payment', 'open_channel', 'close_channel',
        'force_close_channel', 'mutate_liquidity'
    )),
    state TEXT NOT NULL CHECK (state IN (
        'reserved', 'dispatched', 'outcome_unknown', 'completed',
        'failed_before_dispatch', 'expired'
    )),
    created_at_ms INTEGER NOT NULL CHECK (created_at_ms >= 0),
    updated_at_ms INTEGER NOT NULL CHECK (updated_at_ms >= created_at_ms),
    dispatched_at_ms INTEGER,
    completed_at_ms INTEGER,
    result_reference TEXT,
    error_json TEXT CHECK (error_json IS NULL OR json_valid(error_json)),
    FOREIGN KEY (idempotency_id, caller_id, operation)
        REFERENCES idempotency_records(id, caller_id, operation) ON DELETE RESTRICT,
    CHECK (dispatched_at_ms IS NULL OR dispatched_at_ms >= created_at_ms),
    CHECK (completed_at_ms IS NULL OR completed_at_ms >= created_at_ms)
) STRICT;

CREATE INDEX operation_journal_state_idx
    ON operation_journal (state, updated_at_ms);

CREATE TABLE reconciliation_items (
    id TEXT PRIMARY KEY CHECK (length(id) BETWEEN 1 AND 255),
    operation_id TEXT REFERENCES operation_journal(operation_id) ON DELETE RESTRICT,
    payment_hash BLOB CHECK (payment_hash IS NULL OR length(payment_hash) = 32),
    reason TEXT NOT NULL CHECK (reason IN (
        'unknown_outcome', 'event_gap', 'conflicting_observation', 'restart_recovery'
    )),
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'resolved')),
    attempts INTEGER NOT NULL CHECK (attempts BETWEEN 0 AND 4294967295),
    first_seen_at_ms INTEGER NOT NULL CHECK (first_seen_at_ms >= 0),
    updated_at_ms INTEGER NOT NULL CHECK (updated_at_ms >= first_seen_at_ms),
    next_attempt_at_ms INTEGER,
    resolved_at_ms INTEGER,
    last_error_json TEXT CHECK (
        last_error_json IS NULL OR json_valid(last_error_json)
    ),
    CHECK (next_attempt_at_ms IS NULL OR next_attempt_at_ms >= 0),
    CHECK (
        (status = 'pending' AND resolved_at_ms IS NULL) OR
        (status = 'resolved' AND resolved_at_ms IS NOT NULL)
    )
) STRICT;

CREATE INDEX reconciliation_due_idx
    ON reconciliation_items (status, next_attempt_at_ms, first_seen_at_ms);

CREATE TABLE backend_compatibility_state (
    backend_id TEXT PRIMARY KEY CHECK (length(backend_id) BETWEEN 1 AND 255),
    backend_kind TEXT NOT NULL CHECK (length(backend_kind) BETWEEN 1 AND 64),
    upstream_version TEXT,
    network TEXT NOT NULL CHECK (network IN ('mainnet', 'testnet', 'signet', 'regtest')),
    capabilities_json TEXT NOT NULL CHECK (json_valid(capabilities_json)),
    checked_at_ms INTEGER NOT NULL CHECK (checked_at_ms >= 0),
    expires_at_ms INTEGER NOT NULL CHECK (expires_at_ms >= checked_at_ms)
) STRICT;

CREATE INDEX backend_compatibility_expiry_idx
    ON backend_compatibility_state (expires_at_ms);
