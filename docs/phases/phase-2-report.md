# Phase 2 completion report

Phase: 2 — Domain model and public contracts

Status: Complete; approval gate reached

Date: 2026-07-17

Upstream commits inspected: No new upstream API was consumed. The Phase 0 pins
remain the evidence baseline, including LDK Server `0e4434d7083ae9926c73f26e7cd52f00bde44d37`
and BTCPay Server `856967c34811e91adfdb6f78958f267f37be8ed4`.

Files changed: Domain modules under `crates/gateway-domain`, protobuf generation
under `crates/gateway-api`, `proto/gateway/v1/gateway.proto`, ADR 0002, the API
compatibility policy, architecture index, dependency policy, lockfile, and
changelog.

Features completed: Backend-neutral types for network, node information,
health, balances, invoices, inbound and outgoing payments, payment states,
peers, channels, capabilities, normalized errors, idempotency, reconciliation,
and operation metadata. The versioned `gateway.v1` schema defines contractual
read and payment boundaries without implementing a server or backend client.

Tests added: Serialization round trips, amount and reconciliation overflow,
invoice boundaries, payment transitions, unknown protobuf enum preservation,
network mismatch and error conversion, secp256k1 public-key and socket-address
validation, capability semantics, duplicate capabilities, and idempotency
conflicts.

Commands run: `cargo fmt --all --check`; workspace Clippy with warnings denied;
locked all-feature workspace tests; workspace API documentation; `cargo deny
check`; `cargo audit --deny warnings`; focused dependency trees; LDK/BTCPay name
scan; `git diff --check`.

Test results: All 22 workspace tests pass. Formatting, Clippy, Rustdoc, Cargo
Audit, and Cargo Deny pass. Cargo Deny retains the existing warning for two
`winnow` versions. Generated API documentation is available under `target/doc`.

Security considerations: Amounts use checked arithmetic and the Bitcoin supply
ceiling; public keys are validated as compressed secp256k1 points; socket
addresses are IP-only and reject port zero; network mismatch fails closed;
idempotency keys are bounded and redacted; ambiguous timeout outcomes require
reconciliation; public errors exclude backend payloads. CC0-1.0 was explicitly
allowed for the reviewed `secp256k1` dependencies.

Known limitations: Protobuf comments define wire field bounds, but enforcement
belongs to future transport-to-domain conversion. The schema is contractual
only: there is no gRPC server, LDK client, persistence, authentication, or
monetary dispatch. Generated Rust stays in `OUT_DIR` and is not source-controlled.

Unresolved questions: Decide before public release whether package-versioned RPC
paths are sufficient or a separate version-discovery RPC is useful. Revisit
whether the compact wire `Payment` envelope should split by direction before v1
is declared stable.

Risks: Prematurely treating the experimental v1 draft as frozen could preserve
an awkward payment envelope. Unknown values must remain conservative during
future adapter conversion, and transport validation must enforce every
documented size and identifier invariant.

Recommended next phase: Phase 3 — read-only LDK Server client, after explicit
approval.

Approval required: Yes. No Phase 3 work has begun.
