# LDK Server Phase 3 contract evidence

Research date: 2026-07-17. This document records the exact upstream contract
used to implement the read-only Phase 3 adapter. It is evidence for one pinned
revision, not an upstream stability or production-readiness claim.

## Source and artifact provenance

The authoritative checkout was `lightningdevkit/ldk-server` commit
[`0e4434d7083ae9926c73f26e7cd52f00bde44d37`](https://github.com/lightningdevkit/ldk-server/commit/0e4434d7083ae9926c73f26e7cd52f00bde44d37).
The inspected workspace packages are local path packages at that commit:

| Package | Manifest version | Provenance |
| --- | --- | --- |
| `ldk-server` | `0.1.0` | pinned repository workspace |
| `ldk-server-client` | `0.1.0` | [`ldk-server-client/Cargo.toml`](https://github.com/lightningdevkit/ldk-server/blob/0e4434d7083ae9926c73f26e7cd52f00bde44d37/ldk-server-client/Cargo.toml) |
| `ldk-server-grpc` | `0.1.0` | [`ldk-server-grpc/Cargo.toml`](https://github.com/lightningdevkit/ldk-server/blob/0e4434d7083ae9926c73f26e7cd52f00bde44d37/ldk-server-grpc/Cargo.toml) |

The pinned root `Cargo.lock` resolves `ldk-node` as version `0.8.0+git` from
revision
[`f2e44fdd21490ff3fa90445d7a28b19cfd020c3d`](https://github.com/lightningdevkit/ldk-node/commit/f2e44fdd21490ff3fa90445d7a28b19cfd020c3d).
This transitive revision, rather than the contemporary LDK Node branch head, is
the relevant implementation underneath the pinned LDK Server.

## Protobuf identity

The canonical sources are the four files under
[`ldk-server-grpc/src/proto`](https://github.com/lightningdevkit/ldk-server/tree/0e4434d7083ae9926c73f26e7cd52f00bde44d37/ldk-server-grpc/src/proto).
Their SHA-256 digests are:

| File | SHA-256 |
| --- | --- |
| `api.proto` | `f28db98334358645af91acdca23aa9dbff45ceac18119b3a53dd3b32ccf942a5` |
| `error.proto` | `41f45f9e784ae892ac2909149fa43b6bfeb2dadba85ac69fac910ad463ba9ad1` |
| `events.proto` | `183b5d6c72875d42ee1945797d4599ca04c0510d8c3a47cea40998cf30acc85e` |
| `types.proto` | `67ace8a5f7766b7f7deb875ca998abe636ace72dd0a68fc070f0b03d55fe9099` |

A descriptor set was generated from all four files with `libprotoc 31.1`, the
proto directory as the only include path, `--include_imports`, and no source-info
flag. The resulting 28,768-byte descriptor has SHA-256
`56f6a99418a993ddd62219acb3894024bcc2e012b17b403a5d886cff13817521`.
The generation recipe is deliberately recorded because descriptor bytes can
change with protoc version or flags even when the schema does not.

The protobuf package is `api`, the only service is `api.LightningNode`, and its
wire prefix is `/api.LightningNode/`. There is no version component in the
package or service name. Compatibility must therefore be tied to the pinned
schema digest and tested adapter, not inferred from a versioned protobuf
namespace.

## Permitted Phase 3 RPCs

The canonical service declaration is
[`api.proto`](https://github.com/lightningdevkit/ldk-server/blob/0e4434d7083ae9926c73f26e7cd52f00bde44d37/ldk-server-grpc/src/proto/api.proto).
Phase 3 permits only these unary read calls:

| RPC | Request | Response | Phase 3 use |
| --- | --- | --- | --- |
| `GetNodeInfo` | `GetNodeInfoRequest` | `GetNodeInfoResponse` | identity, network, sync observations |
| `GetBalances` | `GetBalancesRequest` | `GetBalancesResponse` | balance snapshot |
| `ListPeers` | `ListPeersRequest` | `ListPeersResponse` | peer read model |
| `ListChannels` | `ListChannelsRequest` | `ListChannelsResponse` | channel read model |
| `GetPaymentDetails` | `GetPaymentDetailsRequest` | `GetPaymentDetailsResponse` | payment lookup by upstream payment ID |
| `ListPayments` | `ListPaymentsRequest` | `ListPaymentsResponse` | bounded payment discovery/reconciliation reads |

Inbound and outbound lookup are not separate RPCs. Both use the shared payment
records exposed by `GetPaymentDetails`/`ListPayments`; the gateway must map and
validate direction explicitly. Stable identifier retention across restart is
not established by this schema.

There is no dedicated health, readiness, capability-discovery, API-version, or
build-version RPC at this revision. `GetNodeInfo` exposes node and sync data, but
must not be renamed or represented as an upstream health/version contract.
Backend reachability, authentication state, expected network, and pinned-schema
compatibility are gateway-derived health components.

The inspected `api.proto` service declaration contains no `ServerInfo` message
or similarly named RPC, and `GetNodeInfoResponse` contains node identity,
network, listening addresses, chain tip, and synchronization fields only. It
does not carry the LDK Server version, Git revision, schema digest, or capability
flags. Consequently Phase 3 cannot negotiate compatibility at runtime through
the pinned upstream API. Compatibility metadata is deployment-side evidence:
the exact server commit, the protobuf digests above, and the gateway adapter
version must be kept together and verified by the live compatibility suite.
Adding a synthetic server-info response would falsely imply an upstream
guarantee and is therefore deferred until an exact upstream contract exists.

## Request authentication bytes

The exact implementation is in the upstream
[`ldk-server-client`](https://github.com/lightningdevkit/ldk-server/blob/0e4434d7083ae9926c73f26e7cd52f00bde44d37/ldk-server-client/src/client.rs)
and server
[`service.rs`](https://github.com/lightningdevkit/ldk-server/blob/0e4434d7083ae9926c73f26e7cd52f00bde44d37/ldk-server/src/service.rs).

For every gRPC request:

1. Prost serializes the protobuf request payload.
2. `encode_grpc_frame` prepends the standard five-byte gRPC frame header: one
   compression byte followed by the four-byte big-endian payload length.
3. The client obtains `timestamp`, an unsigned 64-bit count of whole seconds
   since the Unix epoch.
4. The HMAC-SHA256 key is the UTF-8 byte sequence of the API-key string.
5. HMAC input is exactly `timestamp.to_be_bytes()` (eight bytes), followed by
   the complete framed gRPC body from step 2. HTTP headers and the URL are not
   signed.
6. The request header is ASCII `x-auth: HMAC <decimal timestamp>:<lowercase
   HMAC hex>`.

The server parses the decimal timestamp as `u64` and accepts it when
`server_now.abs_diff(timestamp) <= 60` seconds. This is a symmetric 60-second
tolerance, so timestamps exactly 60 seconds away are accepted and larger
differences are rejected. The server then recomputes the HMAC over the raw body
bytes it received and compares the typed HMAC values.

Consequences:

- signing only protobuf payload bytes is incompatible; the five-byte gRPC frame
  header is part of the authenticated body;
- an ordinary metadata-only interceptor cannot implement this contract unless
  it also has the final framed bytes;
- the timestamp window limits stale replay but does not provide a nonce or
  per-request replay cache;
- the shared API key identifies the node client collectively, not an individual
  gateway caller, role, or BTCPay store;
- clock-skew failure must map to authentication failure without logging the key
  or HMAC header.

## TLS trust model

The server TLS implementation is
[`util/tls.rs`](https://github.com/lightningdevkit/ldk-server/blob/0e4434d7083ae9926c73f26e7cd52f00bde44d37/ldk-server/src/util/tls.rs).
It loads a configured PEM certificate/private key or generates a self-signed
ECDSA P-256 certificate. Generated certificates always include `localhost` and
`127.0.0.1` as subject alternative names and add configured `tls.hosts`. The
generated private key is created with mode `0400` on supported platforms. The
server advertises HTTP/2 through ALPN.

The rustls server is configured with `with_no_client_auth()`. Therefore this is
not mutual TLS. Client authentication is the separate shared HMAC header.

The supplied client requires the server certificate PEM. Unary calls add it as
a reqwest root certificate. The streaming client builds an otherwise empty
rustls root store from the supplied certificate, enforces HTTPS and HTTP/2, and
uses normal rustls server-name/certificate verification with no client
certificate. Phase 3 must preserve certificate-chain and hostname/IP SAN
validation and must not introduce an accept-any verifier, plaintext fallback,
or silent trust on first use. The configured endpoint host must match a SAN in
the trusted certificate.

## Prohibited surface

Phase 3 is read-only. The adapter and diagnostics CLI must not expose or invoke
any of the following RPC groups even though they exist in the pinned schema or
upstream all-purpose client:

- on-chain receive or send;
- BOLT11/BOLT12/JIT invoice creation, manual claim, or manual fail;
- BOLT11, BOLT12, spontaneous, or unified payment send;
- peer connect or disconnect;
- channel open, update, cooperative close, force close, splice in, or splice
  out;
- signing with the node key;
- pathfinding-score export, graph browsing, invoice/offer decode, forwarded
  payment listing, metrics, or event subscription unless separately approved by
  the Phase 3 scope owner.

`SubscribeEvents` is server-streaming but best-effort at this revision and has
no replay cursor. It is not an authoritative replacement for payment queries.
No generic public `call`, raw generated client, endpoint path, or protobuf
request escape hatch may bypass the Phase 3 allow-list.

## Implementation and review consequences

1. Keep upstream generated messages and authentication framing private to
   `gateway-ldk-client`.
2. Validate the returned network from `GetNodeInfo` before reporting the backend
   ready. Mainnet remains disabled independently of backend response.
3. Bound deadlines and pagination. Read retries must never be implemented as a
   generic layer that later mutation calls inherit.
4. Treat absent, unknown, negative, or overflowing upstream values as mapping
   errors or unavailable data; never coerce them into zero or Supported.
5. Record the schema digest, upstream commit, transitive LDK Node revision, and
   tested authentication behavior in compatibility metadata.
6. Test missing/wrong/expired/future/body-mismatched HMAC, untrusted certificate,
   wrong SAN, wrong network, backend unavailable, and every permitted successful
   read. Review verbose logs for the API key, `x-auth`, certificate/key content,
   and raw protobuf bodies.
