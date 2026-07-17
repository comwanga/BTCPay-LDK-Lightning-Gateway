# Architecture index

This directory indexes architecture evidence and decisions. The project is
experimental and regtest-first; these documents do not claim production
readiness or upstream endorsement.

## Current architecture

- [Ecosystem map](ecosystem-map.md): pinned upstream components, verified
  contracts, trust boundaries, and compatibility gaps.
- [ADR 0001: Standalone gateway with stable consumer API](../decisions/0001-integration-boundary.md):
  accepted Phase 0 integration boundary and alternatives.
- [BTCPay/LDK operation matrix](../compatibility/btcpay-ldk-operation-matrix.md):
  required operations and upstream coverage.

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

