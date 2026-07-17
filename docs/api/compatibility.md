# Public API compatibility policy

The gateway API is experimental and has no production support promise. This
policy defines how Phase 2 contracts are reviewed so early consumers can test
against explicit rules. It does not make LDK Server API compatibility stable.

## Compatibility boundary

The public contract is gateway-owned and backend-neutral. Public packages use an
explicit major version (`gateway.v1`). LDK Server protobuf types stay in the
private backend adapter, while BTCPay types stay in the consumer adapter.
Repository releases and protobuf package versions are related but independent.

## Safe changes within one major version

- Add a field with a new number and safe absence behavior.
- Add a new message, RPC, or capability.
- Add an enum value when readers retain unknown numeric values and use a
  conservative fallback.
- Clarify documentation without changing observable semantics.

## Breaking changes

- Renumbering or reusing a field or enum value.
- Changing type, unit, presence, validation, default, or meaning.
- Renaming a package/service/RPC or changing its request or response type.
- Removing behavior without reserving identifiers and providing migration.
- Mapping a previously unknown state to success or permitting an operation that
  was previously rejected.

Breaking changes require a new package major version and an ADR. During the
experimental pre-release period, maintainers may make such changes without a
long deprecation window, but must label them clearly and never silently reinterpret
stored or in-flight monetary operations.

## Unknown values and fields

Receivers accept unknown protobuf fields and preserve them when the runtime can
round-trip them. Externally sourced enums use zero as `UNSPECIFIED`; unknown
numeric values remain distinguishable from all known variants. They must not be
treated as settled, succeeded, authorized, healthy, or supported.

If an unknown value affects a read, return it as unknown with safe diagnostics.
If it affects a mutation, authorization decision, reconciliation transition, or
network selection, fail closed or leave the outcome pending for reconciliation.

## Review checklist

- Public names contain no unnecessary `Ldk`, `Btcpay`, backend RPC, or generated
  upstream message terminology.
- Fields state units and presence semantics; conversions check overflow.
- Network, public key, socket address, state transition, and capability
  invariants are tested.
- Unknown enum numbers and unknown fields have cross-version tests.
- Removed identifiers are reserved by name and number.
- Errors and metadata cannot expose credentials or unbounded backend text.
- Timeout and retry semantics preserve unknown outcomes and idempotency.
- The generated descriptor/API documentation is reviewed as part of the diff.

See [ADR 0002](../decisions/0002-versioned-domain-contract.md) for the decision,
security impact, alternatives, and reversal plan.

## Phase 2 public-name review

Review snapshot: 2026-07-17.

The `gateway.v1` package, `GatewayService`, RPCs, and message names are
backend-neutral. No BTCPay or LDK generated type appears in the wire schema.
References to BTCPay/LDK in crate descriptions and documentation describe the
project and private adapter boundary; they are not public wire coupling.

The review resolved the following points before freezing the Phase 2 draft:

- Network naming uses `NETWORK_MAINNET`, matching the domain and avoiding an
  ambiguous use of “Bitcoin.”
- Capability constraints use the backend-neutral `compatibility_requirement`;
  raw backend responses remain prohibited.
- Security-sensitive and diagnostic strings have normative maximum sizes in
  protobuf comments. Runtime validation remains mandatory before use.
- Package-versioned RPC paths define compatibility in Phase 2, while
  `GetNodeInfoResponse.api_version` identifies the implementation. A separate
  discovery or negotiation RPC remains a pre-release design question; any
  future negotiation must fail closed rather than silently downgrade.
- Identifier and hash byte lengths are normative in protobuf comments and must
  be enforced by conversion tests.
- A singular wire `Payment` remains a compact observation envelope for v1. The
  Rust domain keeps inbound and outgoing records separate; new direction-only
  wire fields require explicit presence rules or a future split before release.
