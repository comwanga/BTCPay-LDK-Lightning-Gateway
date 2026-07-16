# LDK Server / LDK Node reconnaissance

Date: 2026-07-16

Scope: Phase 0 research only; no implementation decisions or production-readiness claim.

## Authoritative revisions

| Upstream | Branch HEAD inspected | Source |
|---|---|---|
| `lightningdevkit/ldk-server` | `0e4434d7083ae9926c73f26e7cd52f00bde44d37` | <https://github.com/lightningdevkit/ldk-server/commit/0e4434d7083ae9926c73f26e7cd52f00bde44d37> |
| `lightningdevkit/ldk-node` | `a271ce67e983ad73d684251b15c96e20d0b3ae24` | <https://github.com/lightningdevkit/ldk-node/commit/a271ce67e983ad73d684251b15c96e20d0b3ae24> |

These are moving branch heads, not compatibility promises. The LDK Server README explicitly says the project is work in progress, its APIs are under development and breaking changes should be expected, and it is not tested for production use: <https://github.com/lightningdevkit/ldk-server#project-status>.

## Verified repository and runtime facts

LDK Server is a Rust workspace whose README identifies these relevant crates: `ldk-server` (daemon), `ldk-server-cli`, `ldk-server-client` (authenticated TLS gRPC client), and `ldk-server-grpc` (generated protobuf/shared types). The canonical definitions are stated to be under `ldk-server-grpc/src/proto/`: <https://github.com/lightningdevkit/ldk-server/tree/0e4434d7083ae9926c73f26e7cd52f00bde44d37/ldk-server-grpc/src/proto>.

The sample configuration at the pinned tree is the authoritative evidence for the following deployment facts: <https://github.com/lightningdevkit/ldk-server/blob/0e4434d7083ae9926c73f26e7cd52f00bde44d37/contrib/ldk-server-config.toml>.

- Default gRPC bind is documented as `127.0.0.1:3536`.
- The sample network is `regtest`; Lightning listen address is `localhost:9735`.
- LDK/BDK state is persisted beneath `storage.disk.dir_path` (platform default if omitted).
- Exactly one chain source is required: Bitcoin Core RPC, Electrum, or Esplora. The sample demonstrates regtest Bitcoin Core RPC and public Electrum/Esplora alternatives.
- TLS has certificate and private-key paths; defaults are beneath the storage directory. `hosts` augments an allow-list which always includes `localhost` and `127.0.0.1`.
- Optional Tor SOCKS configuration applies only to OnionV3 peer connections, not ordinary IPv4 peers or Electrum.
- The configuration contains optional LSPS2 client and explicitly **experimental** LSPS2 service settings. It is not evidence for LSPS1 support.
- Metrics are optional and independently support HTTP Basic Auth. Metrics credentials are not evidence of gRPC authentication.
- Optional async-payments role may be `client` or `server`; this does not by itself establish a gateway-useful event subscription API.

## Protobuf service and RPC inventory

### Verification status

A later root review shallow-cloned the pin and mechanically verified one
`LightningNode` service with 38 RPCs: 37 unary calls and server-streaming
`SubscribeEvents`. The exact inventory is in the operation matrix.

What is verified:

- Transport is gRPC with Protobuf; the protobuf tree above is canonical.
- The repository supplies a Rust client specifically described as making authenticated TLS gRPC calls: <https://github.com/lightningdevkit/ldk-server/tree/0e4434d7083ae9926c73f26e7cd52f00bde44d37/ldk-server-client>.
- The repository README says its MCP bridge exposes the **unary** LDK Server RPC surface. This suggests unary calls exist broadly, but is not proof that no streaming RPC exists; inspect every service declaration.

Generated descriptors (`protoc --descriptor_set_out`) remain preferable for
field-level compatibility CI and should be added in Phase 2.

## Authentication and TLS

Verified facts are consequential:

- LDK Server generates/uses a server certificate and private key and the supplied Rust client is described as an **authenticated TLS** client.
- Certificate hostname trust is configurable through `tls.hosts`, with loopback names always included.
- Requests carry a timestamped `x-auth` HMAC-SHA256 covering the raw gRPC body.
  The examined surface has no client certificate or per-RPC authorization.

Therefore, do **not** claim mutual TLS or gateway-grade authorization. This is
server-authenticated TLS plus shared-secret request authentication. Restrict
early experiments to loopback and add gateway caller identity independently.

Metrics Basic Auth and LSPS2's optional protocol token are separate facilities and must never be treated as gRPC control-plane credentials.

## Events, polling, and reconciliation

LDK Node itself has an event-consumption contract (`next_event`/async equivalent followed by `event_handled`) and durable payment listing/lookup concepts. However, exposure by LDK Server is a separate question. No verified protobuf evidence gathered here establishes:

- a server-streaming event RPC;
- replayable sequence numbers or durable cursors;
- acknowledgement semantics;
- retention duration;
- ordering or duplicate guarantees;
- lookup by payment hash/id for every inbound and outbound state.

Consequently, gateway correctness must be designed around authoritative polling/lookups and durable local reconciliation. Events, if the pinned proto proves they exist, may reduce latency only. A timeout or stream disconnect must yield unknown/reconciliation-required state, never definitive payment failure. The unary-only wording for the MCP surface must not be mistaken for proof either way about the underlying gRPC API.

## Operation-support gaps (conservative matrix)

This matrix distinguishes underlying LDK Node concepts from **verified LDK Server RPC exposure**. “Unverified” means no gateway capability may be advertised yet.

| Required gateway operation | LDK Server exposure at pinned commit | Notes |
|---|---|---|
| Node info / network / balances / API version | Unverified | Proto inventory required; do not infer version negotiation from crate/package versions. |
| Fixed BOLT11 invoice | Unverified | Underlying LDK Node supports receipt, but server request/response and expiry units need source verification. |
| Amountless BOLT11 invoice | Unverified | Underlying node concept exists; server exposure unknown. |
| Decode invoice | Unverified | Safe to implement locally later only after an explicit architecture decision; not evidence of server support. |
| Inbound payment lookup | Unverified | Critical reconciliation blocker. |
| Cancel invoice | Unverified / likely gap | Never advertise without an exact RPC and semantics. |
| Send fixed/amountless BOLT11 | Unverified | Need fee limit, retry, and returned-ID semantics. |
| Outgoing payment lookup | Unverified | Critical unknown-outcome blocker. |
| Abandon payment | Unverified | Separate from LDK retry abandonment semantics. |
| Keysend | Unverified | Deferred unless exact API is present. |
| List/connect/disconnect peers | Unverified | Peer-address parsing and SSRF policy remain gateway responsibilities. |
| List/open/close channels | Unverified | Cooperative versus force-close must be distinct RPCs/fields. |
| Channel configuration | Unverified | Exact mutable fields and persistence semantics required. |
| Splicing | Unsupported for planning | No verified LDK Server API; do not expose. |
| LSPS1 client/service | Unsupported for planning | Not present in examined sample config. |
| LSPS2 client/service | Configuration exists; RPC exposure unverified | Service is explicitly experimental. |
| Event stream/replay | Unverified | Polling remains mandatory. |
| Idempotency keys | Unverified | Gateway must provide durable idempotency regardless. |
| Capability discovery | Unverified | Gateway needs a version-pinned capability adapter, not optimistic probing of mutations. |

## API instability and versioning consequences

LDK Server's own status warning makes a raw pass-through API unsuitable for BTCPay. The gateway should pin exact upstream commits, vendor or checksum the protobuf descriptor, keep generated types private to the LDK transport crate, and expose its own versioned domain API. Unknown enum values and newly added fields must degrade safely. Startup compatibility checks must distinguish “reachable but unsupported” from unhealthy.

There is no verified server API-version negotiation in the gathered evidence. Do not equate a Cargo crate version, Git commit, protobuf package name, or node software string with an explicit compatibility protocol.

LDK Node is an implementation dependency of LDK Server; the independently pinned current LDK Node head is useful for ecosystem comparison but does not prove which LDK Node revision LDK Server actually builds. The exact `Cargo.lock`/`Cargo.toml` dependency revision at the pinned LDK Server commit must be recorded before a compatibility claim.

## Gateway-impact conclusions

1. Start Phase 2 with a read-only, loopback-only connector and certificate pinning/trust validation; do not promise mTLS.
2. Generate the RPC inventory and a checked-in descriptor hash before writing mappings.
3. Treat lookup support for inbound and outbound payments as a release blocker, not a convenience.
4. Keep reconciliation polling even if an event RPC is found.
5. Report every unverified operation as `Unknown`/`Unavailable`, never `Supported`.
6. Keep mainnet disabled: upstream explicitly says LDK Server is not tested for production use.
7. Separate LSPS2 experimental configuration from core invoice/payment capability and defer liquidity automation.

## Maintainer questions

1. Which LDK Server commits/releases are intended as integration compatibility points, and is a stable protobuf package/version planned?
2. Is the gRPC client authenticated only by server-certificate verification, or is there a supported client-identity/authentication mechanism? What is the recommended remote-deployment trust model?
3. Are TLS certificates generated automatically on first start, and what pinning/rotation workflow is supported without opening a trust-on-first-use attack?
4. Is there or will there be a capability/API-version RPC distinct from node information?
5. Which RPC is authoritative for inbound payment settlement after missed events or restart? Can it look up by payment hash indefinitely?
6. Which RPC is authoritative for outgoing payment outcome after a client timeout? Are payment IDs caller-supplied or server-generated?
7. Are monetary/channel mutations idempotent, and can callers provide stable IDs?
8. Does any event API provide replay, cursor, ordering, retention, or at-least-once guarantees?
9. What are the exact semantics of payment-send completion: dispatch accepted, terminal success, or another state?
10. Are cooperative close and force close unambiguously separated, and can force close be disabled administratively?
11. Is LSPS2 service expected to remain experimental, and is LSPS1 intentionally absent?
12. What protobuf backward-compatibility policy applies to field numbers, enum additions, RPC removal, and package changes?

## Evidence limitations

The exact HEAD hashes above were independently verified during the same Phase 0 effort. The raw sample configuration and repository README/workspace descriptions were inspected. Network/tool interruption prevented full pinned-source extraction of the protobuf files, client TLS implementation, server interceptors, and LDK Server's locked LDK Node dependency. Those are explicitly blocked items, not assumptions. No implementation should begin against those interfaces until they are resolved.
