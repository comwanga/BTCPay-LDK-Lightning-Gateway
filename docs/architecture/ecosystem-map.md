# Ecosystem map

Phase 0 snapshot: 2026-07-16. This document describes verified upstream
interfaces; it does not claim production readiness or upstream endorsement.

## Source baseline

| Repository | Inspected HEAD |
| --- | --- |
| `btcpayserver/btcpayserver` | [`856967c34811e91adfdb6f78958f267f37be8ed4`](https://github.com/btcpayserver/btcpayserver/commit/856967c34811e91adfdb6f78958f267f37be8ed4) |
| `btcpayserver/BTCPayServer.Lightning` | [`98604231c4fdf032a435766a1c79c94e8ccb9487`](https://github.com/btcpayserver/BTCPayServer.Lightning/commit/98604231c4fdf032a435766a1c79c94e8ccb9487) |
| `btcpayserver/btcpayserver-plugin-template` | [`ebc4d8891aa5de03cb54edceda566fe5b3110d46`](https://github.com/btcpayserver/btcpayserver-plugin-template/commit/ebc4d8891aa5de03cb54edceda566fe5b3110d46) |
| `btcpayserver/btcpayserver-docker` | [`92c7eab8b1f69a84c6396d740b53876781b3870e`](https://github.com/btcpayserver/btcpayserver-docker/commit/92c7eab8b1f69a84c6396d740b53876781b3870e) |
| `lightningdevkit/ldk-server` | [`0e4434d7083ae9926c73f26e7cd52f00bde44d37`](https://github.com/lightningdevkit/ldk-server/commit/0e4434d7083ae9926c73f26e7cd52f00bde44d37) |
| `lightningdevkit/ldk-node` | [`a271ce67e983ad73d684251b15c96e20d0b3ae24`](https://github.com/lightningdevkit/ldk-node/commit/a271ce67e983ad73d684251b15c96e20d0b3ae24) |

These are reconnaissance pins, not supported-version promises.

## Integration path

```text
BTCPay checkout and services
  -> BTCPayServer.Lightning ILightningClient adapter (thin, in process)
  -> versioned gateway gRPC API (stable consumer boundary)
  -> Rust domain/reconciliation/idempotency core
  -> private LDK transport adapter
  -> LDK Server gRPC LightningNode service
  -> LDK Node / BDK / Bitcoin backend
```

BTCPay plugins run in the BTCPay process and share its trust and failure
boundary. The gateway and LDK Server therefore remain separate daemons. Docker
integration must use generator fragments rather than editing generated Compose
output.

## Verified BTCPay contract

At the pinned Lightning repository,
`src/BTCPayServer.Lightning.Common/ILightningClient.cs` requires:

- invoice lookup by string ID and payment hash, bounded/unbounded listing,
  fixed/parameterized creation, and `Listen()`;
- outgoing payment lookup/listing and three `Pay` overloads;
- node info, balance, deposit address, peer connection, channel listing, and
  channel opening;
- cancellation tokens on every asynchronous method.

`ILightningInvoiceListener.WaitInvoice(CancellationToken)` returns one observed
invoice at a time. It has no cursor, replay, or acknowledgement contract.
`PayResult.Unknown`, added to support timeout-and-poll behavior, is the correct
adapter target for uncertain outcomes. Existing backends include CLN, LND,
Eclair, Charge, LNbank, LNDhub, and Phoenixd, but Docker's first-class bundled
choices are a smaller set.

Connection strings are semicolon-delimited key/value records selected by a
`type` discriminator. A gateway adapter should follow that convention, redact
all secrets, and reject unknown/duplicate security-sensitive keys.

## Plugin and authorization boundary

The official template and [plugin documentation](https://docs.btcpayserver.org/Development/Plugins/)
show in-process plugins deriving from `BaseBTCPayServerPlugin`, registering
services and hooks through dependency injection. Authorization should reuse
BTCPay store/server policies; custom permission names start with `btcpay.` and
are scoped through BTCPay's permission infrastructure. Gateway permissions must
remain narrower and independently enforced because a BTCPay credential must not
become an unrestricted LDK control credential.

## Verified LDK Server surface

The canonical `ldk-server-grpc/src/proto/api.proto` contains one
`LightningNode` service. It has 37 unary methods and one server-streaming method:

- node/wallet: `GetNodeInfo`, `GetBalances`, `OnchainReceive`, `OnchainSend`;
- BOLT11: `Bolt11Receive`, `Bolt11ReceiveForHash`, `Bolt11ClaimForHash`,
  `Bolt11FailForHash`, two JIT receive variants, `Bolt11Send`;
- other payments: `Bolt12Receive`, `Bolt12Send`, `SpontaneousSend`,
  `UnifiedSend`;
- channels: `OpenChannel`, `SpliceIn`, `SpliceOut`, `UpdateChannelConfig`,
  `CloseChannel`, `ForceCloseChannel`, `ListChannels`;
- payment records: `GetPaymentDetails`, `ListPayments`,
  `ListForwardedPayments`;
- peers: `ConnectPeer`, `DisconnectPeer`, `ListPeers`;
- utilities/graph: `SignMessage`, `VerifySignature`,
  `ExportPathfindingScores`, `DecodeInvoice`, `DecodeOffer`, and four graph
  queries;
- events: server-streaming `SubscribeEvents`.

The transport uses HTTP/2 TLS. The supplied client pins the server certificate
and sends `x-auth: HMAC <timestamp>:<digest>`, where HMAC-SHA256 covers the
big-endian timestamp and raw gRPC request body. The server accepts only a
limited clock window. This provides server authentication, request integrity,
and shared-secret client authentication; it is not mutual TLS, caller identity,
key scoping, or authorization.

`SubscribeEvents` broadcasts payment and channel envelopes from a bounded
channel. It has no replay cursor or acknowledgement. [LDK Server issue #245](https://github.com/lightningdevkit/ldk-server/issues/245)
explicitly describes it as best effort. Events improve latency only; payment
queries and durable gateway observations provide recovery.

## Stability and blockers

LDK Server declares itself work in progress, subject to breaking API changes,
and not tested for production use. Its REST/RabbitMQ API was replaced by gRPC in
April 2026. Current LDK Node issues document payment-store/event divergence and
restart reconciliation gaps. Consequently:

- mainnet remains disabled;
- exact LDK Server and transitive LDK Node revisions must be pinned;
- protobuf descriptors and mappings must be compatibility-tested;
- all monetary mutations need gateway idempotency before dispatch;
- timeouts after dispatch remain unknown and are never automatically retried;
- capabilities are version-qualified, not inferred from method names alone.

Detailed evidence is retained in `docs/research/`.
