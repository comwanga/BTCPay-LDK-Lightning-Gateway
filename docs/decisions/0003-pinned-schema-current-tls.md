# ADR 0003: Pin the LDK schema and use a current TLS transport

- Status: Accepted for Phase 3
- Date: 2026-07-17
- Related: [ADR 0001](0001-integration-boundary.md), [ADR 0002](0002-versioned-domain-contract.md)

## Context

LDK Server commit `0e4434d7083ae9926c73f26e7cd52f00bde44d37`
contains the protobuf and body-bound HMAC contract selected in Phase 0. Its
all-purpose Rust client pins Rustls 0.21 and `rustls-webpki` 0.101.7. The Phase
3 supply-chain gate found active certificate-validation advisories in that
WebPKI release. Ignoring them would weaken the authenticated boundary.

## Decision

Consume only `ldk-server-grpc` from the exact upstream Git revision. The private
adapter implements the five approved unary reads using the pinned gRPC framing
and `x-auth` HMAC contract, but sends them through current Reqwest and Rustls.
Rustls uses manual roots, so only the explicitly configured LDK Server
certificate is trusted. Redirects, plaintext, URI credentials, queries,
fragments, and generic upstream dispatch are disabled.

Generated upstream types and endpoints remain private to
`gateway-ldk-client`. No mutation or event method is exposed.

## Alternatives considered

1. Use the pinned all-purpose client unchanged. Rejected because its TLS graph
   fails the advisory policy.
2. Ignore the WebPKI advisories. Rejected because certificate identity is a
   required Phase 3 control.
3. Follow upstream main for newer dependencies. Rejected because a floating API
   invalidates the reviewed schema and HMAC evidence.
4. Copy the complete upstream client. Rejected because it includes unnecessary
   mutation and streaming code.

## Consequences

The gateway owns a small amount of gRPC-over-HTTP/2 framing and must test it
against the pinned server. TLS can receive security updates without changing
the protobuf contract. Prost 0.11 remains alongside the gateway API's newer
Prost generation until upstream changes its schema crate.

## Security impact

This removes known-vulnerable certificate verification, trusts only the
configured private root, preserves server-name verification, prohibits
redirects, and keeps HMAC credentials redacted and file-backed. Wire tests must
still prove valid authentication, wrong-key and wrong-certificate rejection,
body binding, timeouts, and secret-safe errors.

## Compatibility impact

Wire compatibility stays tied to the exact upstream commit and descriptor hash.
Only the HTTP/TLS implementation differs. Any framing, authentication, or
protobuf change requires a new evidence review before updating the revision.

## Reversal strategy

The private adapter can be replaced with an audited upstream client once it
uses a supported TLS graph and matches the pinned contract. The gateway domain
and public `gateway.v1` API do not need to change.
