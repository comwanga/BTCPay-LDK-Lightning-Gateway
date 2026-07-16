# Upstream issue and pull-request history

Research date: 2026-07-16. Scope: the Phase 0 repositories named in
`masterplan.md`, with detailed selection limited to history that changes the
gateway design. GitHub issue and pull-request pages, and the public GitHub API
behind those pages, are the authority for state and dates. A closed pull request
is called "merged" only where GitHub reports a non-null `merged_at` value.

## Baseline revisions

These were the default-branch heads returned during the review. They identify
the moving upstream snapshots against which the history was interpreted; they
are not dependency pins.

| Repository | Default-branch commit observed |
| --- | --- |
| `lightningdevkit/ldk-server` | `0e4434d7083ae9926c73f26e7cd52f00bde44d37` (2026-07-08) |
| `lightningdevkit/ldk-node` | `a271ce67e983ad73d684251b15c96e20d0b3ae24` (2026-07-16) |
| `btcpayserver/BTCPayServer.Lightning` | `98604231c4fdf032a435766a1c79c94e8ccb9487` (2026-07-13) |
| `btcpayserver/btcpayserver` | `856967c34811e91adfdb6f78958f267f37be8ed4` (2026-07-16) |

The plugin-template and Docker repositories were searched for the same terms,
but no issue/PR was selected as changing payment, reconciliation, capability,
peer/channel, or liquidity semantics. Their source and commit inventories belong
in the broader Phase 0 ecosystem report.

## LDK Server: transport and API evolution

- [PR #176, Replace REST and RabbitMQ with gRPC](https://github.com/lightningdevkit/ldk-server/pull/176)
  was merged 2026-04-09 as
  `17d3f6f07b0a14cba186de76dc22341212360e1b`. It replaced two transports with
  unary/server-streaming gRPC and a bounded broadcast-backed
  `SubscribeEvents`. This is recent, integration-breaking churn and supports a
  versioned gateway boundary rather than exposing the raw upstream protobuf to
  BTCPay.
- [Issue #245, resumable `SubscribeEvents`](https://github.com/lightningdevkit/ldk-server/issues/245)
  is open since 2026-07-09. It states that the current stream is best-effort:
  disconnected, restarting, slow, or lagged consumers can miss events, with no
  replay cursor. The proposal is at-least-once delivery with a durable event
  index and an explicit too-old-cursor response. **Blocker:** until this lands
  and is version-verified, an invoice listener cannot be the correctness source;
  persist observations and reconcile through payment queries after every gap or
  restart.
- [PR #193, channel events](https://github.com/lightningdevkit/ldk-server/pull/193)
  was merged 2026-05-18 as
  `4a4dcc9dfa86bea17635a9545b785ce044f4e0f8`. Channel notifications therefore
  exist on newer commits, but inherit the best-effort stream limitation and
  cannot replace `ListChannels` for authoritative state.
- [PR #240, optimize paginated payment listing](https://github.com/lightningdevkit/ldk-server/pull/240)
  was closed 2026-07-03 **without merge**. It attempted to remove an N+1 query
  pattern (up to 101 SQLite queries for a 100-item page) and align an index with
  cursor ordering. This is performance-risk evidence for full rescans: gateway
  reconciliation must use bounded pages, cursors, jitter, and backlog metrics,
  and should test the selected backend commit under realistic history sizes.
- [PR #207, bind authentication HMAC to request bodies](https://github.com/lightningdevkit/ldk-server/pull/207)
  was merged 2026-05-18 as
  `c25167f73d866c7f1cbbe797a9736b3c2a3da9a0`. Earlier timestamp-only signatures
  could be replayed with altered content inside the permitted window. The client
  must implement the body-bound contract for the pinned version; auth behavior
  is part of compatibility negotiation, not a timeless assumption.
- [PR #198, expose network in node info](https://github.com/lightningdevkit/ldk-server/pull/198)
  was merged 2026-05-06 as
  `bf4d8bd5be283068a8988750827c858f294e8524`. This enables a startup network
  guard on sufficiently new backends; older versions must be rejected or require
  another verified source rather than silently assuming Bitcoin mainnet.
- [PR #229, log version and commit hash](https://github.com/lightningdevkit/ldk-server/pull/229)
  was merged 2026-06-24 as
  `8163f4fe139368613959bf4f10b19ee6a5b9b4ab`. It improves operator diagnostics
  but does not itself establish an RPC version-negotiation contract. Record the
  backend-reported/build identity where available and maintain explicit tested
  commit ranges.

## LDK Node: payment correctness gaps inherited by the server

The following open issues were filed against a code basis explicitly recorded
in the tracker as `73be359ec5e8cddfc2463b8ed04bf2de038cdcd1`.

- [Issue #966, Payment Persistence Gap Matrix](https://github.com/lightningdevkit/ldk-node/issues/966)
  is open since 2026-07-06. It documents independent persistence of LDK channel
  state, LDK Node `PaymentStore`, and its user event queue. Listed outcomes
  include invisible payable invoices, received/sent events without durable
  payment history, duplicate app events, and records not loaded after paginated
  startup reads. This is direct evidence that the gateway must not mirror one
  upstream view and call it authoritative.
- [Issue #967, stable IDs/deduplication for user events](https://github.com/lightningdevkit/ldk-node/issues/967)
  is open since 2026-07-07. Replayed events lack stable identities, so restarts
  may generate duplicate application events. Gateway settlement processing must
  be idempotent by payment identity and normalized state; do not claim
  exactly-once notification semantics.
- [Issue #968, terminal events with missing payment records](https://github.com/lightningdevkit/ldk-node/issues/968)
  is open since 2026-07-07. A success/failure event can be queued while the
  payment API has no corresponding durable record; a missing successful record
  can also weaken duplicate-payment protection. The gateway therefore needs its
  own pre-dispatch idempotency journal and an inspectable
  `RequiresReconciliation`/unknown-outcome state.
- [Issue #969, reconcile outbound payments on restart](https://github.com/lightningdevkit/ldk-node/issues/969)
  is open since 2026-07-07. Dispatch to LDK occurs before LDK Node persists its
  pending payment record, and no startup pass was found to reconcile
  `ChannelManager::list_recent_payments()` with `PaymentStore`. Outcomes include
  an in-flight payment invisible to APIs or a permanently pending local record
  that blocks retry. **Blocker:** never auto-retry a timed-out dispatch; query
  repeatedly, preserve unknown outcome, and require operator-visible recovery
  when upstream cannot resolve it.

## BTCPay Lightning abstraction and wallet direction

- [BTCPayServer.Lightning PR #106, graceful payment timeout](https://github.com/btcpayserver/BTCPayServer.Lightning/pull/106)
  was merged 2022-10-31 as
  `ca85529b34e98cd8736af496f71cbd2c5b15ad08`. It introduced
  `PayResult.Unknown` after a 30-second timeout, with callers expected to poll
  `GetPayment`. This matches the gateway rule that transport timeout is not
  definitive payment failure and gives the C# adapter a native semantic target.
- [BTCPayServer.Lightning PR #174, LND listener restart fix](https://github.com/btcpayserver/BTCPayServer.Lightning/pull/174)
  was merged 2026-02-10 as
  `d361f633c869168938e7407f8cc4f0a85f3afb7b`. Before the fix, restarting LND
  could leave BTCPay creating invoices whose paid state was never updated until
  BTCPay itself restarted. The LDK adapter needs restart/disconnect contract
  tests and polling recovery even if it also supplies a listener.
- [BTCPayServer.Lightning PR #172, liquidity report](https://github.com/btcpayserver/BTCPayServer.Lightning/pull/172)
  was closed 2025-07-05 without GitHub reporting a merge. It proposed a
  `LiquidityReport`, initially for Core Lightning only, to support
  [BTCPay PR #6824](https://github.com/btcpayserver/btcpayserver/pull/6824),
  which remains open. **Implication:** there is no safely assumed settled,
  backend-neutral liquidity interface. Keep liquidity capability-qualified,
  distinguish known capacity from unavailable/estimated fields, and prepare any
  BTCPay abstraction change as a small upstream proposal.
- [BTCPayServer.Lightning PR #84, Better Channel Management APIs](https://github.com/btcpayserver/BTCPayServer.Lightning/pull/84)
  has remained open since 2022-06-29. This is evidence that channel-management
  extension points are not an established stable surface. Keep management in the
  gateway API first; add only minimal backend-neutral C# extensions after current
  source inspection and maintainer agreement.
- [BTCPay issue #7159, integrated Lightning wallet plugin](https://github.com/btcpayserver/btcpayserver/issues/7159)
  is an open grant draft since 2026-02-03. Its direction closely matches this
  project: an external plugin, backend capability detection, graceful degradation,
  and no backend-specific plugin code, with sending, peers, and channels limited
  to the abstraction. Coordinate before building Phase 13 to avoid a competing
  wallet plugin and propose reusable capability interfaces instead.
- [BTCPay issue #5604, Lightning wallet connect UI redesign](https://github.com/btcpayserver/btcpayserver/issues/5604)
  is open since 2023-12-22 and explicitly includes LDK/plugin connection choices,
  but says the UI direction still requires discussion. The gateway configuration
  plugin should remain thin and BTCPay-native; do not hard-code a new core wallet
  setup flow based on an unresolved design issue.

## Consequences for later phases

1. Pin exact LDK Server and transitive LDK Node commits in regtest and compatibility
   CI. Treat transport, auth signing, fields, and event semantics as versioned.
2. Make gateway storage authoritative only for gateway idempotency, correlations,
   cursors, and observations, not for Lightning wallet truth. Reconcile multiple
   upstream views and retain disagreements.
3. Start durable outgoing-operation records before dispatch. A post-dispatch
   timeout maps to unknown outcome, is never automatically dispatched again, and
   is polled until resolved or explicitly escalated.
4. Treat `SubscribeEvents` as an acceleration path. On connect/reconnect/restart,
   run bounded payment/invoice/channel queries; deduplicate all observations.
5. Model capability state with explanations and version requirements. In
   particular, channel management and liquidity cannot be inferred merely from
   the gateway knowing an operation name.
6. Before Phase 11/13, ask BTCPay maintainers whether work should extend the
   proposed integrated-wallet plugin (#7159), and whether minimal channel and
   liquidity interfaces are welcome in `BTCPayServer.Lightning`.

## Research limitations

The configured `gh` credential was expired, so this review used public GitHub
pages/API and did not inspect private maintainer discussion, draft review threads,
or cross-repository project-board state. Issue/PR state is a point-in-time result.
Re-check every selected item and the pinned source immediately before implementing
the phase it affects.
