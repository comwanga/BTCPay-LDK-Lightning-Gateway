# Gateway threat model

Status: Initial model for the experimental regtest/signet phases

The gateway is a privileged control plane between BTCPay and LDK Server. It is
not production-ready and mainnet remains disabled.

## Assets and trust boundaries

Protected assets include LDK API credentials, gateway authorization context,
idempotency decisions, operation history, reconciliation work, and payment or
channel mutation limits. BTCPay callers, the gateway process, the SQLite file,
the authenticated LDK transport, LDK Server, and Bitcoin Core are separate
trust boundaries.

The SQLite database is authoritative only for gateway decisions. LDK Server is
authoritative for Lightning wallet, payment, and channel state.

## Current controls

- LDK transport uses pinned certificates, HTTPS/HTTP2, body-bound HMAC, bounded
  responses, timeouts, cancellation, and redacted credentials.
- Mainnet and non-loopback gateway listeners remain disabled.
- No mutation API exists yet.
- Idempotency identity uses caller and operation scope plus a one-way key hash.
- Conflicting normalized request bodies are rejected transactionally.
- Unknown mutation outcomes cannot transition to failure without authoritative
  evidence and are retained for reconciliation.
- SQLite uses strict constraints, foreign keys, full synchronous WAL writes,
  migration checks, write checks, integrity checks, and bounded lock waits.
- Stored and logged errors use safe normalized gateway errors.

## Threats requiring continued treatment

- A malicious local caller could replay requests, exhaust idempotency storage,
  inject control characters into logs, or race mutations. Gateway API
  authentication, authorization, size limits, rate limits, and structured log
  escaping are required before mutations.
- A compromised BTCPay account must be restricted to its store and narrow
  gateway permissions.
- A compromised gateway can use LDK credentials and alter operational state.
  Process isolation, least-privilege filesystem access, credential rotation,
  audit logging, and deployment hardening remain required.
- A compromised LDK Server can lie about state. The gateway can preserve
  observations and inconsistencies but cannot prove backend honesty.
- Database tampering can remove idempotency protection or fabricate terminal
  results. Filesystem permissions, protected backups, integrity checks, and
  reconciliation reduce but do not eliminate this risk. SQLite integrity checks
  do not provide cryptographic authenticity.
- Stolen credentials, transport interception, stale certificates, dependency
  compromise, malformed protobufs, request amplification, and denial of service
  require the controls and tests assigned to later phases.
- Peer addresses can become an SSRF-like network access path. Only validated IP
  socket addresses may reach future peer-management operations.
- Unsafe mainnet activation remains blocked by configuration and the complete
  production-readiness gate in the master plan.

## Security invariants

- Never log or persist seed phrases, private keys, authentication tokens, or raw
  idempotency keys.
- Never retry a monetary or channel mutation without a committed idempotency
  record.
- Never interpret transport failure, gateway restart, or database contention as
  authoritative payment failure.
- Never discard unresolved operation or reconciliation state through routine
  retention.
- Never silently replace, downgrade, or recreate an incompatible database.
