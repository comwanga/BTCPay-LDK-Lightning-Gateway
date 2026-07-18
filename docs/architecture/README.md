# Architecture index

This directory indexes architecture evidence and decisions. The project is
experimental and regtest-first; these documents do not claim production
readiness or upstream endorsement.

## Current architecture

- [Ecosystem map](ecosystem-map.md): pinned upstream components, verified
  contracts, trust boundaries, and compatibility gaps.
- [ADR 0001: Standalone gateway with stable consumer API](../decisions/0001-integration-boundary.md):
  accepted Phase 0 integration boundary and alternatives.
- [ADR 0002: Versioned backend-neutral domain and public contract](../decisions/0002-versioned-domain-contract.md):
  public model ownership, wire versioning, and unknown-value rules.
- [ADR 0003: Pinned schema with current TLS transport](../decisions/0003-pinned-schema-current-tls.md):
  pinned LDK wire compatibility without the obsolete upstream TLS graph.
- [BTCPay/LDK operation matrix](../compatibility/btcpay-ldk-operation-matrix.md):
  required operations and upstream coverage.
- [Public API compatibility policy](../api/compatibility.md): additive and
  breaking-change rules plus the contract review checklist.
- [Pinned LDK Server Phase 3 contract](../research/ldk-phase3-contract.md):
  read-only RPC allow-list, authentication bytes, TLS trust, and schema hashes.
- [Gateway storage operations](../operations/storage.md): durable state,
  backup, restore, integrity, and retention procedures.
- [Threat model](../security/threat-model.md): current controls and remaining
  security work.

The intended data path is:

```text
BTCPay Server
  -> thin C# ILightningClient adapter
  -> versioned gateway API
  -> Rust policy, idempotency, and reconciliation boundary
  -> private LDK Server transport adapter
  -> LDK Server
```

The gateway is a separate process. LDK protobuf messages do not form its public
consumer contract. Events are hints; authoritative queries and reconciliation
must resolve missed or ambiguous outcomes. Mainnet remains disabled until an
explicit later readiness decision.

## Decision process

Material changes to process boundaries, public contracts, persistence ownership,
authentication, network safety, or upstream integration require a numbered ADR.
An ADR should record context, decision, alternatives, security and compatibility
effects, and reversal strategy. Supersede prior decisions rather than silently
rewriting their history.

Ideas not approved for the current phase belong in [the backlog](../backlog.md).
