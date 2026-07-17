# Phase 0 completion report

Phase: 0 — Repository and ecosystem reconnaissance

Status: Complete; approval gate reached

Date: 2026-07-16

Approval required: Yes, before any Phase 1 work

## Executive summary

The proposed integration is feasible only behind a standalone compatibility and
reliability gateway. BTCPay already has a suitable thin adapter boundary, and
LDK Server exposes most required node, invoice, payment, peer, and channel
operations. The important gaps are semantic: no stable capability/version RPC,
no upstream idempotency key, no ordinary invoice cancellation or payment
abandonment, a best-effort non-replayable event stream, unsettled BTCPay channel
and liquidity extensions, and active upstream payment-persistence/restart work.
LDK Server remains explicitly non-production-tested. Mainnet is blocked.

## Upstream commits inspected

- BTCPay Server: `856967c34811e91adfdb6f78958f267f37be8ed4`
- BTCPayServer.Lightning: `98604231c4fdf032a435766a1c79c94e8ccb9487`
- BTCPay plugin template: `ebc4d8891aa5de03cb54edceda566fe5b3110d46`
- BTCPay Docker: `92c7eab8b1f69a84c6396d740b53876781b3870e`
- LDK Server: `0e4434d7083ae9926c73f26e7cd52f00bde44d37`
- LDK Node: `a271ce67e983ad73d684251b15c96e20d0b3ae24`

## Verified interfaces and findings

- BTCPay's `ILightningClient` has 20 asynchronous methods covering invoice and
  payment lookup/listing, creation/payment, listening, node/balance, deposit,
  peer connect, and channel list/open. Cancellation is pervasive.
- `ILightningInvoiceListener` is pull-style `WaitInvoice`; it has no replay
  contract. `PayResult.Unknown` supports timeout followed by lookup.
- Plugins are trusted in-process extensions. Store/server authorization must use
  BTCPay policies; daemon authorization remains independently enforced.
- LDK Server has one service with 38 RPCs: 37 unary and server-streaming
  `SubscribeEvents`. The exact inventory is in the operation matrix.
- LDK authentication is TLS server verification plus a shared-key, timestamped,
  request-body-bound HMAC. It is not mTLS or scoped authorization.
- `SubscribeEvents` is bounded and best effort. Events cannot be correctness
  authority; durable observations plus bounded query reconciliation are required.

## Unavailable or unstable operations

- No verified capability/API-version negotiation RPC.
- No caller-supplied idempotency field for payment/channel mutations.
- No ordinary BOLT11 cancel or outgoing-payment abandon RPC.
- BTCPay has no settled peer-list/disconnect, channel-close/configure, force-close,
  or liquidity contract in `ILightningClient`.
- LSPS1 is absent; LSPS2/JIT functionality is experimental and not a core
  compatibility promise.
- LDK Server's API and auth changed materially during 2026. Exact pins and
  descriptor checks are mandatory.

## Authentication, event, and reconciliation conclusion

Use LDK's certificate verification and HMAC exactly as pinned, but place a
separate authenticated/authorized gateway API in front of it. Do not expose the
LDK shared secret to BTCPay stores. Reconnect event streams for responsiveness,
then reconcile through paginated payment/channel queries. Persist pre-dispatch
idempotency and unresolved observations. A post-dispatch timeout maps to unknown
outcome and must never trigger automatic redispatch.

## Recommended repository structure

Retain the master plan's monorepo, but introduce crates only in their approved
phase. The eventual boundaries remain `gateway-domain`, `gateway-ldk-client`,
`gateway-storage`, `gateway-api`, `gateway-runtime`, `gateway-cli`, testkit and
conformance crates; a reusable .NET client and thin BTCPay adapter/plugin live
under `integrations/btcpay`; protobuf, deployments, integration tests, scripts,
and documentation remain separate top-level areas. No structural deviation
requires an ADR today.

## Adjustments and revised estimates

- Phase 2 must define descriptor hashing/version-adapter policy and stable
  identifier mappings before finalizing the public contract.
- Phase 3 should add `GetPaymentDetails`/paginated `ListPayments` read paths and
  an event-gap detector, while retaining read-only scope.
- Phase 4 is a hard prerequisite for every monetary/channel mutation.
- Phase 5/6 estimates should include restart and divergent-store fixtures based
  on LDK Node issues #966–#969; these are larger than ordinary RPC mappings.
- Phase 7/8 must separate gateway-only management APIs from BTCPay's existing
  interface and coordinate proposed upstream extensions.
- Phase 9 must supply caller identity and authorization absent from LDK Server.
- Phase 11/13 require maintainer direction on BTCPay issue #7159 and open channel
  and liquidity proposals.
- Phase 14/17 must pin images, LDK Server, transitive LDK Node, and protobuf
  descriptors. Compatibility CI is required before signet claims.
- Phase 16 remains a prerequisite to any mainnet experiment; production readiness
  cannot be scheduled from Phase 0 evidence.

## Blockers and maintainer questions

1. Which LDK Server commits or releases are intended compatibility points, and
   is an explicit API/capability RPC planned?
2. What are the retention and stable-ID guarantees for inbound/outbound payment
   records after restarts and missed events?
3. Can LDK Server accept caller-provided idempotency IDs, or should it expose a
   mutation lookup/dispatch token?
4. Should the BTCPay adapter live upstream in `BTCPayServer.Lightning`, ship only
   with the plugin, or use both paths?
5. Should this work align with BTCPay issue #7159's integrated wallet plugin?
6. Are minimal backend-neutral peer/channel/liquidity interfaces welcome, or
   should those remain plugin calls to the gateway?
7. Is initial Docker distribution desired as a first-class
   `BTCPAYGEN_LIGHTNING` backend or an opt-in additional fragment?
8. What minimum BTCPay version and platform/image matrix should be supported?

## Files changed

- `docs/architecture/ecosystem-map.md`
- `docs/compatibility/btcpay-ldk-operation-matrix.md`
- `docs/decisions/0001-integration-boundary.md`
- `docs/phases/phase-0-report.md`
- supporting evidence in `docs/research/`

## Commands and checks

- inspected `masterplan.md` and repository state;
- queried all six upstream HEAD hashes with `git ls-remote`;
- shallow-cloned the two core API repositories at those HEADs;
- mechanically inventoried `api.proto` service/RPC declarations;
- inspected `ILightningClient` and listener source;
- inspected LDK TLS/HMAC client and API/event documentation;
- reviewed selected open/merged GitHub issues and pull requests;
- ran Markdown/diff consistency checks listed below.

## Security considerations

The LDK credential is a node-wide shared secret; compromise permits privileged
operations. The gateway needs independent caller identity, narrow permissions,
network/mainnet guards, request limits, secret redaction, SSRF defenses, and
durable idempotency. Certificate rotation and clock-skew behavior need tests.

## Known limitations and risks

This is source reconnaissance, not a live regtest compatibility test. No private
maintainer discussions were available. Upstream branch heads and issue states
can change immediately. Exact field-level mappings, error/status translation,
record retention, and transitive LDK Node revision still require their assigned
phases. The largest risks are upstream API churn, missed events, unresolved
payment outcomes, shared-secret blast radius, and premature UI capability claims.

## Recommended next phase

Phase 1 — workspace foundation and quality gates, only after explicit human
approval.

**No Phase 1 work has begun. No production implementation code was created.**
