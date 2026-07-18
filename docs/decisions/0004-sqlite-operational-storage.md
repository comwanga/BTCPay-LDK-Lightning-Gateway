# ADR 0004: SQLite operational storage

Status: Accepted

Date: 2026-07-18

## Context

Gateway mutations must be durably identified before dispatch. A timeout or
restart must not cause the gateway to send the same payment or channel mutation
again. Phase 4 also requires inspectable reconciliation and backend
compatibility state without copying LDK Server wallet data.

## Decision

Use a gateway-owned SQLite database through SQLx 0.8.6. SQL migrations are
embedded in the binary and run at startup. Startup fails when migrations cannot
be applied, the file is not writable, `integrity_check` fails, or foreign-key
violations exist.

Connections enable foreign keys, WAL journaling, `synchronous=FULL`, a bounded
busy timeout, and `trusted_schema=OFF`. Tables use SQLite `STRICT` mode, checks,
foreign keys, and unique constraints. SQLx 0.8.6 is used because it supports the
repository Rust 1.88 toolchain; SQLx 0.9 requires Rust 1.94.

An idempotency reservation and operation-journal entry are committed in one
transaction. The unique identity is caller ID, operation kind, and SHA-256 of
the caller key. The normalized request digest detects conflicting reuse. Raw
idempotency keys are not persisted. Operation lifecycle updates compare the
expected state and update both records in one transaction.

Unknown outcomes and pending reconciliation items are never removed by routine
retention. Terminal operation records use their explicit expiry time. Resolved
reconciliation records use an operator-configured cutoff, and compatibility
observations use their explicit expiry time.

## Consequences

- A single local database is sufficient for the initial standalone daemon.
- SQLite write serialization is handled with a bounded wait and a stable
  `Busy` error; callers must not convert that error into an unprotected retry.
- The database is required operational state and must be backed up and protected
  like other payment infrastructure.
- This decision does not provide high availability or multi-process mutation
  coordination beyond one SQLite database file.
- PostgreSQL and clustered operation remain future decisions.

## Rejected alternatives

- In-memory state cannot survive a crash and cannot protect mutations.
- Storing raw idempotency keys adds disclosure risk without improving lookup.
- Reconstructing state from LDK Server cannot recover caller identity, request
  digests, or pre-dispatch decisions.
- Copying the live main database file without SQLite backup coordination can
  omit WAL state and is not an accepted backup procedure.
