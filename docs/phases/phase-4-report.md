# Phase 4 completion report

Phase: 4 — Gateway persistence and idempotency foundation

Status: Complete; approval gate reached

Date: 2026-07-18

Features completed: The gateway now has embedded SQLite migrations, strict
operational tables, repositories for idempotency, operation journal,
reconciliation, and backend compatibility state, and bounded retention. Startup
requires a writable database, applies migrations, and verifies SQLite and
foreign-key integrity. Raw idempotency keys are hashed before persistence.

Transaction review: Reserving an idempotency identity and creating the operation
journal entry is one transaction. Lifecycle updates compare the expected state
and update the journal and idempotency record in one transaction. Identical
concurrent requests return one stable operation; conflicting bodies are
rejected. Dispatched and unknown-outcome operations are never routine-retention
candidates.

Schema review: The schema uses strict tables, foreign keys, checks, bounded text
identities, fixed-size digests, explicit lifecycle values, and indexes for
expiry, state, and due reconciliation work. Gateway storage does not reproduce
LDK wallet or channel state.

Tests completed: empty migration, migration replay, concurrent idempotency,
conflicting request body, restart-safe state transition, corrupted schema,
read-only database, lock timeout, repository round trips, deduplication,
integrity checks, and unresolved-work retention.

Validation: `cargo +1.88.0 fmt --all --check`, strict all-target/all-feature
workspace Clippy, `cargo +1.88.0 test --workspace --all-features --locked`, and
`cargo +1.88.0 doc --workspace --no-deps --all-features --locked` pass.

Operations and security: Backup, restore, failure response, stored-data scope,
and retention guidance are documented. The initial threat model covers database
tampering, replay, duplicate requests, credential exposure, and unresolved
outcome preservation.

Known limitations: This is single-database local coordination, not clustered
high availability. SQLite integrity checks do not authenticate data. No gateway
mutation API exists, and no LDK wallet data is backed up by this database.

Required review: Inspect the migration schema and transaction boundaries, then
review the concurrency and failure tests.

Approval required: Yes. Do not begin Phase 5 until approved.
