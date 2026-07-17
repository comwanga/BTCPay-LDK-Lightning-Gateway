# Phase 3 completion report

Phase: 3 — Read-only LDK Server client

Status: Complete; approval gate reached

Date: 2026-07-17

Upstream compatibility point: LDK Server commit
`0e4434d7083ae9926c73f26e7cd52f00bde44d37`, including its
`ldk-server-grpc` crate at version `0.1.0`.

Features completed: A private LDK adapter exposes only node information,
balances, peers, channels, and payment-detail lookup. It uses manually pinned
Rustls trust roots, HTTP/2-only gRPC, the upstream body-bound HMAC format,
bounded response reads, request timeouts and cancellation, trailer-aware gRPC
error handling, and network validation before every non-identity read. The
administrative CLI accepts only file-backed credentials and has no mutation
commands.

Live regtest evidence: The pinned LDK Server was compiled and run in Ubuntu
WSL against an isolated Bitcoin Core regtest node. Authenticated `status`,
`peers`, and `channels` calls all succeeded. The fresh node correctly reported
zero peers and channels. A nonexistent payment lookup returned the controlled
`payment was not found` result without a dispatch or retry.

Required negative evidence: A deliberately invalid HMAC key returned
`AuthenticationFailed`; an unrelated certificate returned `BackendUnavailable`;
a signet-configured gateway returned `NetworkMismatch` after observing regtest;
and a closed endpoint returned `BackendUnavailable`. Wire tests independently
cover trailer-only authentication status, wrong certificate, wrong network,
timeout, cancellation, and body-bound authentication framing.

Validation: `cargo +1.88.0 fmt --all --check`,
`cargo +1.88.0 test --locked --workspace`, and strict workspace Clippy all pass
in Ubuntu. The lockfile pins `time` to `0.3.53`, which includes the current
security fix and requires the repository Rust 1.88 MSRV.

Security review: The live LDK Server stdout, stderr, and rotating log were
scanned for the hexadecimal API key and Bitcoin RPC password; neither was
present. Client debug output redacts credentials, configuration parsing does
not echo TOML source, and payment output omits backend failure text.

Known limitations: The pinned upstream protobuf has no server-information,
version, or capability-discovery RPC. The adapter therefore records its exact
upstream pin in this report and ADR 0003, rather than inventing compatibility
metadata. This phase remains regtest-only and exposes no monetary or channel
mutation.

Recommended next phase: Phase 4 — Gateway persistence and idempotency
foundation.

Approval required: Yes. Do not begin Phase 4 until approved.
