# ADR 0001: Standalone gateway with stable consumer API

- Status: Accepted for Phase 0; implementation requires Phase 1 approval
- Date: 2026-07-16

## Context

BTCPay consumes Lightning backends through an in-process C# `ILightningClient`.
LDK Server exposes a rapidly evolving protobuf/gRPC API, explicitly warns of
breaking changes, and is not production-tested. Its shared HMAC credential does
not provide store-scoped authorization, and its event stream is not replayable.

## Decision

Use a standalone Rust gateway as an anti-corruption and reliability boundary.
Expose a gateway-owned, versioned gRPC API to a thin reusable C# client and
BTCPay adapter. Keep LDK protobuf types private to the LDK transport crate. Keep
reconciliation, idempotency, normalized state/error handling, network guards,
and authorization in the gateway. Treat events as hints and queries as recovery
inputs. The optional BTCPay plugin configures and diagnoses the gateway but does
not own payment state machines.

Initial deployment is regtest, loopback/private-network oriented, with mainnet
disabled. Exact upstream revisions and protobuf descriptors are compatibility
inputs.

## Alternatives considered

1. **Direct LDK gRPC calls from the C# adapter.** Rejected because it couples
   BTCPay to unstable protobuf/auth semantics and duplicates reliability logic.
2. **Embed Rust/LDK through FFI.** Rejected as explicitly deferred and because it
   expands the BTCPay process's memory, key, build, and crash boundary.
3. **Expose raw LDK protobuf through a proxy.** Rejected because it provides no
   stable contract or domain normalization.
4. **Put the state machine in the BTCPay plugin.** Rejected because plugins are
   in-process and BTCPay is only the first intended consumer.
5. **Use HTTP as the primary gateway API.** Not selected; gRPC gives typed
   cross-language contracts. A minimal HTTP health endpoint may be considered
   separately.

## Consequences

- Two network hops and an additional daemon/storage component must be operated.
- The C# surface stays small and testable; other consumers can reuse the gateway.
- Version adapters can isolate LDK churn without changing BTCPay.
- Gateway persistence stores only operational records, never reconstructs LDK's
  wallet/channel database.
- Unsupported features remain explicit capabilities rather than optimistic UI.

## Security impact

The gateway becomes a privileged control plane and must authenticate callers,
authorize narrow permissions, validate network and peer addresses, rate-limit,
redact secrets, and protect idempotency records. It pins/verifies LDK TLS and
uses body-bound HMAC without logging the shared key. No plaintext or anonymous
remote control is permitted. Mainnet requires a later explicit readiness gate.

## Compatibility impact

The public gateway API evolves under its own version policy. LDK descriptors,
request/response mappings, auth format, and enum handling are tested per pinned
backend revision. BTCPay integration targets an exact
`BTCPayServer.Lightning` revision and follows its connection-string and
cancellation conventions.

## Reversal strategy

Consumers depend only on the gateway API, so the LDK adapter can be replaced or
another backend added without changing BTCPay. If the daemon boundary proves
unworkable, the domain and API crates remain reusable; moving logic into another
host requires a new ADR and must preserve idempotency and reconciliation data.
