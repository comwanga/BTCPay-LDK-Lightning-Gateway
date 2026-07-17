# ADR 0002: Versioned backend-neutral domain and public contract

- Status: Accepted for Phase 2
- Date: 2026-07-17
- Supersedes: None
- Related: [ADR 0001](0001-integration-boundary.md)

## Context

BTCPay Server and LDK Server evolve independently. LDK Server's protobuf API is
not a stable consumer contract, and BTCPay's `ILightningClient` contains
consumer-specific shapes. Passing either model through the gateway would make
the other system's release cycle part of the gateway API and would obstruct
additional consumers or backend adapters.

Phase 2 needs durable concepts for networks, node health and information,
balances, invoices, inbound and outgoing payments, payment state, peers,
channels, capabilities, normalized errors, idempotency, reconciliation, and
operation metadata. Some upstream states and enum values will be newer than the
gateway code observing them.

## Decision

The gateway owns a backend-neutral domain model and a versioned protobuf
contract. Public protobuf packages use a major-version namespace such as
`gateway.v1`. LDK protobuf messages, generated types, method names, enum numbers,
and authentication details remain private to the LDK transport crate. BTCPay
types and policy names remain private to the C# adapter.

The Rust domain is the semantic source of truth. Transport conversion is
explicit at both boundaries:

```text
consumer transport <-> gateway domain <-> backend transport
```

Public names describe Lightning or gateway concepts, not a current consumer or
backend. Capability reporting makes unsupported behavior explicit. Normalized
errors preserve a stable category and safe diagnostic metadata without exposing
backend error payloads or secrets.

Operation metadata carries correlation and idempotency information needed to
reason about retries and reconciliation. It does not assert that a timed-out
operation failed. Ambiguous monetary results remain unknown/pending until an
authoritative query or reconciliation resolves them.

## Versioning and compatibility rules

Within a published major API version:

1. Existing field numbers, enum numbers, package names, service names, and RPC
   paths are never reused or changed.
2. Removed fields and enum values are marked `reserved` by both number and name.
3. New request fields are optional in behavior and have a safe documented
   default. New response fields are additive.
4. Existing field meaning, units, signedness, validation, presence, and default
   behavior do not change incompatibly.
5. RPCs and messages may be added. Existing RPC request/response types are not
   replaced in place.
6. Clients must ignore and preserve protobuf unknown fields when their runtime
   supports round-trip preservation. Gateways must not reject a message solely
   because it contains unknown fields.
7. Every externally sourced wire enum has an explicit `UNSPECIFIED = 0` value.
   The transport retains unknown numeric values; conversion either maps them to
   a conservative domain state or fails closed. Unknown values never map
   optimistically to success, settled, safe, or supported.
8. A new variant that changes monetary or authorization behavior is handled
   conservatively and surfaced as unknown/unsupported until explicitly mapped.
9. Amount units are encoded in field names or documentation and checked before
   conversion. Overflow, negative values where prohibited, network mismatch,
   invalid public keys, and invalid addresses fail validation.
10. A breaking change requires a new protobuf package major version, an ADR,
    parallel migration support where practical, and a documented retirement
    plan. Repository or crate version changes do not by themselves change the
    wire major version.

Compatibility details and reviewer checks are maintained in
[the API compatibility policy](../api/compatibility.md).

## Security impact

A gateway-owned contract prevents raw backend errors and credentials from
crossing the trust boundary by accident. Conservative unknown handling prevents
new upstream states from becoming false success. Network, amount, key, address,
authorization, and idempotency validation occurs before monetary effects.

Version support must fail closed when a peer requires semantics the gateway
cannot safely provide. Version negotiation must not downgrade authentication,
transport security, network guards, or mutation safety. Diagnostic metadata is
bounded and redacted.

## Compatibility impact

Adapters perform more conversion work and require conformance tests for every
supported upstream revision. Additive public evolution is inexpensive, while
semantic changes require a new major package. BTCPay and LDK updates can be
absorbed independently when their behavior maps to the existing domain.

Unknown enum values must survive transport decoding in a representation that
callers can distinguish from known states. Language-specific generated enum APIs
differ, so cross-language tests must cover unknown numeric values and fields.

## Alternatives considered

1. **Expose LDK Server protobuf directly.** Rejected because it exports an
   unstable backend API and its authentication and state semantics.
2. **Model the public API after BTCPay `ILightningClient`.** Rejected because it
   makes one consumer authoritative and leaks its compatibility constraints.
3. **Use only repository semantic versions.** Rejected because artifact version
   and wire compatibility are separate concerns.
4. **Reject all unknown fields and enum values.** Rejected because it prevents
   safe additive evolution and can turn routine rolling upgrades into outages.
5. **Map unknown states to the nearest known state.** Rejected because an
   optimistic mapping can cause duplicate payment or false settlement.

## Reversal strategy

The public conversion boundary allows the internal Rust model or LDK adapter to
be replaced without changing `gateway.v1`. If a domain abstraction proves
incorrect, introduce a new wire major version alongside the old service, add
translation where semantics permit, migrate consumers, and retire the old
version only under a documented support policy. Do not rewrite or renumber the
published schema.
