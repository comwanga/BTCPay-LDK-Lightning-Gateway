# MASTER IMPLEMENTATION PROMPT

## BTCPay LDK Lightning Gateway

You are the lead systems architect and implementation agent for a production-oriented open-source Bitcoin and Lightning project named:

# BTCPay LDK Lightning Gateway

Build a secure, capability-aware and operationally reliable bridge between BTCPay Server and LDK Server.

The project must allow BTCPay Server to use an LDK Server node as an experimental Lightning backend through a clean integration boundary.

This is not a prototype, hackathon submission, tutorial or disposable proof of concept. Treat it as a serious long-term open-source infrastructure project that must support continued development, testing, review and upstream collaboration.

Do not claim production readiness until the required security, compatibility, recovery and integration testing has been completed.

---

# 1. Core project objective

Create an integration consisting of:

1. A standalone Rust gateway daemon.
2. A thin C# client and adapter for `BTCPayServer.Lightning`.
3. An optional BTCPay Server plugin providing configuration and wallet-management views.
4. A reproducible regtest integration environment.
5. A comprehensive conformance and reliability test suite.
6. Documentation covering architecture, security, deployment, compatibility and contribution workflows.

The primary integration flow is:

```text
BTCPay Server
    │
    │ C# adapter using a stable gateway API
    ▼
BTCPay LDK Gateway
    │
    │ Authenticated LDK Server gRPC
    ▼
LDK Server
    │
    ▼
LDK Node
    │
    ▼
Bitcoin and Lightning Network
```

The Rust gateway is the principal implementation.

The C# component must remain thin. Do not duplicate payment state machines, reconciliation logic or LDK-specific behavior in the C# layer.

---

# 2. Project positioning

The gateway must be designed as a standalone service with BTCPay Server as its first consumer.

Do not tightly couple the internal Rust domain model to BTCPay-specific C# classes.

The Rust gateway should potentially be reusable by:

* other payment processors;
* merchant systems;
* Lightning wallet-management applications;
* monitoring systems;
* integration-test environments;
* language bindings;
* future BTCPay plugins.

Maintain a strict separation between:

1. LDK Server transport.
2. Gateway domain logic.
3. Gateway public API.
4. BTCPay adapter.
5. BTCPay user interface.
6. deployment tooling.

---

# 3. Non-negotiable operating rules

Follow these rules throughout the implementation.

## 3.1 Inspect before implementing

Before changing code:

1. Inspect the current repository.
2. Inspect all relevant upstream repositories.
3. Read current protobuf definitions and public interfaces.
4. Verify API names and types directly from source.
5. Review relevant issues and pull requests.
6. Record assumptions.
7. Identify API instability and unsupported operations.

Never invent an LDK Server endpoint, protobuf field, BTCPay interface or plugin extension point.

When an interface is unavailable:

* document the gap;
* design a local abstraction;
* create a focused upstream proposal where appropriate;
* do not fabricate support.

## 3.2 Phase isolation

Implement only one phase at a time.

At the end of every phase:

1. Stop implementation.
2. Run all required checks.
3. Review the diff.
4. Update documentation.
5. Produce a phase completion report.
6. List unresolved risks and decisions.
7. Wait for explicit human approval before entering the next phase.

Do not begin a later phase automatically.

## 3.3 No hidden scope expansion

Do not add unrelated features because they appear useful.

Every addition must map to:

* an approved phase objective;
* an identified requirement;
* a security requirement;
* a test requirement;
* an explicitly approved upstream compatibility need.

Place other ideas in `docs/backlog.md`.

## 3.4 Safety-first defaults

Until production-readiness requirements are explicitly met:

* default to regtest;
* support signet as an experimental environment;
* disable mainnet by default;
* display clear experimental warnings;
* never generate or expose private keys;
* never log credentials;
* never silently downgrade authenticated transport;
* never assume a payment failed merely because a request timed out;
* never retry a monetary mutation without idempotency protection.

## 3.5 Evidence-driven completion

A feature is not complete because it compiles.

Completion requires:

* implementation;
* unit tests;
* integration tests where applicable;
* negative tests;
* documentation;
* review of logs and errors;
* security considerations;
* compatibility notes.

---

# 4. Initial repository strategy

Use a monorepo initially unless repository constraints strongly justify otherwise.

Recommended structure:

```text
btcpay-ldk-gateway/
├── Cargo.toml
├── Cargo.lock
├── rust-toolchain.toml
├── LICENSE-APACHE
├── LICENSE-MIT
├── README.md
├── SECURITY.md
├── CONTRIBUTING.md
├── CODE_OF_CONDUCT.md
├── CHANGELOG.md
├── deny.toml
├── .editorconfig
├── .gitignore
├── .github/
│   ├── workflows/
│   ├── ISSUE_TEMPLATE/
│   ├── pull_request_template.md
│   └── dependabot.yml
├── crates/
│   ├── gateway-domain/
│   ├── gateway-ldk-client/
│   ├── gateway-api/
│   ├── gateway-storage/
│   ├── gateway-runtime/
│   ├── gateway-cli/
│   ├── gateway-testkit/
│   └── gateway-conformance/
├── integrations/
│   └── btcpay/
│       ├── src/
│       │   ├── BTCPayServer.Lightning.LDKGateway/
│       │   └── BTCPayServer.Plugins.LDKGateway/
│       ├── tests/
│       └── README.md
├── proto/
│   └── gateway/
├── deployments/
│   ├── docker/
│   ├── compose/
│   ├── systemd/
│   └── examples/
├── tests/
│   ├── integration/
│   ├── e2e/
│   ├── failure-injection/
│   └── fixtures/
├── scripts/
└── docs/
    ├── architecture/
    ├── api/
    ├── operations/
    ├── security/
    ├── testing/
    ├── compatibility/
    ├── decisions/
    ├── phases/
    └── backlog.md
```

Adjust the structure only after inspection and document any change in an architecture decision record.

---

# 5. Technology recommendations

## Rust

Use stable Rust compatible with the current LDK Server and LDK Node MSRV where reasonably possible.

Preferred technologies, subject to repository inspection:

* Tokio for asynchronous runtime.
* Tonic for gRPC.
* Prost for protobuf generation.
* Axum only if an HTTP health or administration surface is justified.
* Serde for configuration serialization.
* SQLx or a narrowly scoped persistence implementation.
* SQLite as the default local persistence backend.
* PostgreSQL as an optional future backend.
* Tracing and tracing-subscriber for structured observability.
* Thiserror for domain errors.
* Anyhow only at executable boundaries.
* Rustls for TLS where supported.
* Clap for CLI argument parsing.
* Figment, config or a similarly auditable configuration layer.
* Tower middleware for timeouts, concurrency limits and tracing.
* Secret wrappers that redact values in `Debug` and `Display`.

Do not add a dependency without documenting why it is necessary.

Run:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo doc --workspace --no-deps
cargo audit
cargo deny check
```

## C#

Use the version of .NET required by the current BTCPay Server branch.

Preferred technologies:

* generated protobuf/gRPC client where appropriate;
* dependency injection;
* typed options;
* cancellation tokens;
* structured logging;
* BTCPay-native authorization and UI components;
* xUnit or the test framework already used upstream.

Do not introduce a separate frontend framework into the plugin.

---

# 6. Architectural boundaries

## 6.1 `gateway-domain`

Must contain transport-independent domain models and rules.

Examples:

* node identity;
* network;
* node health;
* invoice;
* payment;
* payment attempt;
* payment status;
* peer;
* channel;
* balances;
* liquidity snapshot;
* capability set;
* idempotency key;
* reconciliation cursor;
* operation result;
* normalized errors.

This crate must not depend directly on:

* Tonic;
* protobuf-generated types;
* BTCPay classes;
* database-specific row types;
* web frameworks.

## 6.2 `gateway-ldk-client`

Responsible for communication with LDK Server.

Responsibilities:

* authenticated TLS connection;
* protobuf request and response mapping;
* API-version compatibility;
* deadlines;
* reconnect behavior;
* endpoint availability detection;
* translation of LDK Server errors into domain errors;
* redaction of sensitive connection material.

Do not expose protobuf-generated types outside this crate except through explicitly approved low-level interfaces.

## 6.3 `gateway-storage`

Responsible for durable gateway state, not LDK wallet state.

Store only what the gateway needs for:

* idempotency;
* request correlation;
* reconciliation;
* event checkpoints;
* payment observations;
* compatibility metadata;
* operational audit events;
* schema migrations.

Do not attempt to duplicate or reconstruct LDK Server’s wallet or channel database.

## 6.4 `gateway-api`

Expose a versioned API consumed by the BTCPay adapter.

Prefer gRPC for the primary API unless a repository-level design review establishes a stronger reason for HTTP.

The public gateway API must be independent of LDK Server’s raw protobuf API. This protects BTCPay from upstream API churn.

## 6.5 `gateway-runtime`

Wire together:

* configuration;
* storage;
* LDK client;
* reconciliation;
* API server;
* health reporting;
* graceful shutdown;
* metrics;
* background tasks.

## 6.6 BTCPay adapter

The BTCPay adapter must translate between:

* `BTCPayServer.Lightning` interfaces;
* gateway API requests and responses.

It must not contain direct LDK Server gRPC calls.

## 6.7 BTCPay plugin

The plugin should provide:

* connection configuration;
* health display;
* capability display;
* wallet summary;
* send-payment interface;
* peers interface;
* channels interface;
* permission enforcement;
* experimental-network warnings.

The plugin must use BTCPay-native styling and authorization patterns.

---

# 7. Required domain behavior

## 7.1 Capability discovery

Create a typed capability model.

At minimum, represent support for:

### Node

* get node info;
* get health;
* get balances;
* get API version.

### Invoices

* create BOLT11 invoice;
* create amountless BOLT11 invoice;
* decode invoice;
* lookup inbound payment;
* cancel invoice, if supported.

### Payments

* send BOLT11 payment;
* send amountless BOLT11 payment;
* lookup outgoing payment;
* estimate or constrain fees;
* abandon payment, if supported;
* keysend, if supported.

### Peers

* list peers;
* connect peer;
* disconnect peer.

### Channels

* list channels;
* open channel;
* cooperative close;
* force close;
* configure channel;
* splice, if ever supported.

### Liquidity

* liquidity snapshot;
* LSPS1 client;
* LSPS1 service;
* LSPS2 client;
* LSPS2 service.

Each capability must have more information than a Boolean where necessary.

Recommended state:

```text
Supported
Unsupported
Unavailable
Experimental
Unknown
VersionRestricted
ConfigurationDisabled
```

Include an optional explanation and upstream API requirement.

Never expose a UI action merely because the gateway understands its name. The connected backend must advertise or successfully verify support.

## 7.2 Payment state

Create a normalized payment state machine.

Possible states:

```text
Unknown
Created
Pending
InFlight
Succeeded
Failed
Abandoned
Expired
RequiresReconciliation
```

Do not collapse transport errors into payment failures.

For example:

* request timeout does not mean payment failure;
* broken gRPC connection does not mean payment failure;
* gateway restart does not mean payment failure;
* missing optional metadata does not mean unpaid;
* duplicated notifications must not duplicate settlement effects.

## 7.3 Reconciliation

Implement reconciliation as a first-class subsystem.

It must:

1. recover after gateway restart;
2. recover after LDK Server restart;
3. handle temporary transport failure;
4. re-query authoritative state;
5. deduplicate repeated observations;
6. retain unresolved states for later inspection;
7. avoid silently discarding paid invoices;
8. emit structured operational events;
9. use bounded retries with jitter;
10. avoid retry storms.

The gateway must not rely exclusively on transient event streams.

Use event notifications for responsiveness and authoritative state queries for correctness.

## 7.4 Idempotency

Require idempotency protection for monetary or channel mutations, including:

* outgoing payments;
* channel opens;
* channel closes;
* future liquidity purchases.

An idempotency record should include:

* caller identity;
* operation;
* idempotency key;
* normalized request digest;
* creation time;
* current state;
* response or result reference;
* expiry policy.

Reject reuse of an idempotency key with a different request body.

## 7.5 Error model

Create stable error categories such as:

```text
InvalidArgument
AuthenticationFailed
AuthorizationDenied
UnsupportedCapability
BackendUnavailable
BackendNotReady
NetworkMismatch
InsufficientFunds
InsufficientLiquidity
InvoiceExpired
InvoiceAlreadyPaid
PaymentInFlight
PaymentFailed
PeerConnectionFailed
ChannelOperationFailed
TimeoutWithUnknownOutcome
Conflict
RateLimited
Internal
```

Preserve safe diagnostic context without leaking secrets.

---

# 8. Security requirements

Create and maintain `docs/security/threat-model.md`.

Address at least:

* malicious local caller;
* compromised BTCPay account;
* compromised gateway;
* compromised LDK Server;
* man-in-the-middle transport attack;
* stolen API credentials;
* replayed request;
* duplicate payment request;
* unauthorized channel mutation;
* SSRF through peer addresses;
* log injection;
* secret leakage;
* denial of service;
* database tampering;
* network mismatch;
* unsafe mainnet activation;
* dependency compromise;
* protobuf resource exhaustion.

## Authentication

Use mutually authenticated or otherwise strongly authenticated transport where supported.

Requirements:

* no unauthenticated remote control;
* no plaintext remote control by default;
* certificate verification;
* explicit trust configuration;
* secret redaction;
* certificate rotation documentation;
* startup failure on invalid secure configuration;
* local development exceptions must be explicit and restricted to loopback.

## Authorization

Design gateway-level permissions:

```text
node.read
payments.read
payments.send
peers.read
peers.manage
channels.read
channels.manage
liquidity.read
liquidity.manage
admin.configure
```

BTCPay authorization must map to the narrowest gateway permissions.

## Input validation

Validate:

* Bitcoin network;
* BOLT11 invoice;
* invoice expiry;
* amount;
* maximum fee;
* node public key;
* socket address;
* channel amount;
* push amount;
* idempotency key length;
* metadata size;
* request body size;
* pagination bounds;
* timeout bounds.

Never permit unrestricted URL fetching or arbitrary shell execution.

## Mainnet guard

Mainnet must initially require all of:

1. explicit configuration flag;
2. matching BTCPay and LDK networks;
3. startup acknowledgement;
4. experimental warning;
5. configured payment and channel limits;
6. secure authentication;
7. persistent storage;
8. passing production-readiness checks.

Do not enable mainnet merely because the backend reports `bitcoin`.

---

# 9. Observability requirements

Implement structured logs with:

* operation name;
* correlation ID;
* request ID;
* idempotency key hash, not raw secret material;
* backend state;
* duration;
* normalized result;
* retry count.

Do not log:

* private keys;
* seed phrases;
* TLS private keys;
* authentication tokens;
* raw secret files;
* sensitive invoice metadata unless explicitly safe.

Expose health states:

```text
Healthy
Degraded
Unhealthy
Starting
Reconciling
NetworkMismatch
AuthenticationFailure
MigrationRequired
UnsupportedBackendVersion
```

Implement separate:

* liveness;
* readiness;
* backend connectivity;
* storage health;
* reconciliation health.

Metrics should eventually include:

* backend request latency;
* backend errors;
* reconnects;
* payments by normalized state;
* reconciliation backlog;
* reconciliation age;
* idempotency conflicts;
* active peer count;
* active channel count;
* inbound capacity;
* outbound capacity.

Avoid high-cardinality labels such as payment hashes or node IDs.

---

# 10. Testing strategy

The project requires several testing levels.

## Unit tests

Cover:

* domain validation;
* state transitions;
* error mapping;
* capability resolution;
* idempotency rules;
* network matching;
* configuration parsing;
* redaction;
* retry policy;
* reconciliation decisions.

## Contract tests

Verify mappings between:

* LDK Server protobuf types;
* gateway domain types;
* gateway public protobuf types;
* C# generated client types;
* BTCPay Lightning models.

## Integration tests

Run against a real LDK Server instance on regtest.

Test:

* connection;
* authentication;
* node information;
* balances;
* invoice creation;
* payment;
* payment lookup;
* peer connection;
* channel operations where practical;
* gateway restart;
* LDK Server restart;
* temporary connection loss.

## End-to-end tests

Run:

```text
Bitcoin Core regtest
        +
LDK Server node A
        +
second Lightning node or LDK Server node B
        +
BTCPay LDK Gateway
        +
BTCPay Server
```

Verify that a BTCPay invoice can be created, paid and settled through the LDK-backed integration.

## Failure-injection tests

Test:

* backend timeout before a payment response;
* backend timeout after payment dispatch;
* duplicated payment request;
* duplicated event;
* missing optional payment amount;
* gateway crash during an in-flight payment;
* LDK restart;
* Bitcoin Core restart;
* stale certificate;
* wrong network;
* corrupted gateway database copy;
* unavailable capability;
* malformed protobuf request;
* peer address failure;
* insufficient outbound liquidity;
* invoice expiry during retry.

## Conformance suite

Create a reusable gateway conformance suite that can validate:

* payment lifecycle behavior;
* idempotency;
* error normalization;
* capability reporting;
* health reporting;
* restart recovery.

---

# 11. Development phases

Do not combine phases.

After every phase, stop and produce the required checkpoint report.

---

## PHASE 0 — Repository and ecosystem reconnaissance

### Objective

Establish verified technical facts before implementation.

### Tasks

1. Inspect:

   * `btcpayserver/btcpayserver`;
   * `btcpayserver/BTCPayServer.Lightning`;
   * `btcpayserver/btcpayserver-plugin-template`;
   * `btcpayserver/btcpayserver-docker`;
   * `lightningdevkit/ldk-node`;
   * `lightningdevkit/ldk-server`.

2. Identify:

   * BTCPay Lightning interfaces;
   * current Lightning backend implementations;
   * connection-string conventions;
   * invoice listener behavior;
   * payment-result expectations;
   * plugin loading architecture;
   * authorization policies;
   * LDK Server protobuf endpoints;
   * LDK Server authentication;
   * LDK Server event or polling facilities;
   * API-version instability;
   * currently unsupported operations.

3. Search open and merged issues and PRs for:

   * LDK;
   * LDK Server;
   * Lightning wallet plugin;
   * backend capabilities;
   * invoice reconciliation;
   * payment listener;
   * channel management;
   * peer management;
   * liquidity reporting.

4. Produce:

   * `docs/architecture/ecosystem-map.md`;
   * `docs/compatibility/btcpay-ldk-operation-matrix.md`;
   * `docs/decisions/0001-integration-boundary.md`;
   * `docs/phases/phase-0-report.md`.

5. Record exact upstream commit hashes used during analysis.

### Required review gate

Stop after documentation.

Do not create production implementation code.

### Completion report

Report:

* verified interfaces;
* available LDK Server endpoints;
* unavailable operations;
* unstable APIs;
* recommended integration boundary;
* blockers;
* revised phase estimates;
* questions requiring maintainer input.

Wait for approval.

---

## PHASE 1 — Workspace foundation and quality gates

### Objective

Create a clean, auditable Rust workspace without implementing monetary operations.

### Tasks

1. Initialize workspace structure.
2. Configure:

   * formatting;
   * Clippy;
   * tests;
   * documentation checks;
   * dependency audit;
   * dependency policy;
   * license policy;
   * conventional commits or documented commit policy.
3. Add:

   * README;
   * security policy;
   * contribution guide;
   * code of conduct;
   * architecture index;
   * changelog;
   * issue templates;
   * PR template.
4. Implement minimal typed configuration.
5. Implement secret-redaction primitives.
6. Add CI for Linux.
7. Add Windows and macOS checks where practical.
8. Add Docker build skeleton without LDK integration.
9. Add empty crate-level architectural contracts.

### Tests

* configuration parsing;
* invalid configuration;
* secret redaction;
* workspace compilation;
* minimal CLI behavior.

### Required review gate

Run all quality commands.

Review dependency tree.

Review generated files.

Update `docs/phases/phase-1-report.md`.

Stop and wait for approval.

---

## PHASE 2 — Domain model and public contracts

### Objective

Define stable gateway concepts before connecting to LDK Server.

### Tasks

Implement domain types for:

* network;
* node information;
* health;
* balance;
* invoice;
* inbound payment;
* outgoing payment;
* payment state;
* peer;
* channel;
* channel state;
* capabilities;
* normalized errors;
* idempotency;
* reconciliation item;
* operation metadata.

Create the gateway protobuf contract.

Do not copy raw LDK Server protobuf messages as the public contract.

Add explicit versioning.

Define backward-compatibility rules.

### Tests

* serialization round trips;
* validation boundaries;
* state transitions;
* unknown enum handling;
* network mismatch;
* amount overflow;
* invalid public keys;
* invalid socket addresses;
* error conversion;
* capability semantics.

### Required review gate

Generate API documentation.

Review all public names.

Review whether any LDK-specific concept leaked into the public API unnecessarily.

Record decisions in ADRs.

Stop and wait for approval.

---

## PHASE 3 — Read-only LDK Server client

### Objective

Connect securely to LDK Server and expose read-only operations.

### Initial operations

Subject to verified upstream APIs:

* server/API information;
* node information;
* balances;
* list peers;
* list channels;
* lookup inbound payment;
* lookup outbound payment;
* backend health.

### Tasks

1. Generate or consume current LDK Server protobuf bindings.
2. Implement authenticated transport.
3. Implement timeouts and cancellation.
4. Map responses into domain models.
5. Map errors.
6. Implement compatibility metadata.
7. Detect network mismatch.
8. Add a CLI for read-only diagnostics.
9. Add mock transport tests.
10. Add live regtest tests.

### Security constraint

No monetary or channel mutation in this phase.

### Required review gate

Demonstrate:

* successful authenticated connection;
* failed authentication;
* wrong certificate;
* wrong network;
* backend unavailable;
* successful read-only calls.

Review logs for secret leakage.

Stop and wait for approval.

---

## PHASE 4 — Gateway persistence and idempotency foundation

### Objective

Create durable operational state before adding mutations.

### Tasks

1. Implement SQLite persistence.
2. Add migrations.
3. Add repositories for:

   * idempotency;
   * operation journal;
   * reconciliation items;
   * backend compatibility state.
4. Add transactional boundaries.
5. Add safe startup migration behavior.
6. Add backup guidance.
7. Add database integrity checks.
8. Add retention policy configuration.

### Tests

* migration from empty database;
* migration replay;
* concurrent idempotency request;
* conflicting idempotency body;
* crash-safe state transition;
* corrupted schema handling;
* read-only filesystem;
* database lock handling.

### Required review gate

Inspect schema.

Inspect transaction boundaries.

Run concurrency tests.

Document what is and is not stored.

Stop and wait for approval.

---

## PHASE 5 — Invoice creation and inbound settlement

### Objective

Support inbound BOLT11 payment lifecycle reliably.

### Tasks

Subject to verified upstream support:

1. Create fixed-amount invoice.
2. Create amountless invoice if supported.
3. Decode and validate invoice.
4. Lookup inbound payment.
5. Normalize inbound states.
6. Add payment observation persistence.
7. Add polling-based reconciliation.
8. Add event support only if the current LDK Server API exposes a reliable mechanism.
9. Deduplicate observations.
10. Handle gateway and LDK restarts.
11. Expose gateway API methods.
12. Add CLI commands.

### Reliability requirements

Do not mark an invoice unpaid solely because:

* one notification was missing;
* metadata was temporarily absent;
* transport disconnected;
* a poll timed out.

### Tests

* invoice creation;
* settlement;
* amountless invoice where supported;
* expired invoice;
* duplicated settlement observation;
* gateway restart;
* LDK restart;
* delayed state visibility;
* wrong-network invoice;
* malformed invoice.

### Required review gate

Run live regtest settlement tests repeatedly.

Review state machine.

Review reconciliation records.

Stop and wait for approval.

---

## PHASE 6 — Outgoing payments

### Objective

Implement safe BOLT11 sending with unknown-outcome handling.

### Tasks

1. Validate invoice before dispatch.
2. Enforce network.
3. Enforce configurable amount limits.
4. Enforce fee limits where supported.
5. Require idempotency key.
6. Record operation before dispatch.
7. Send payment.
8. Normalize result.
9. Reconcile timeout-with-unknown-outcome.
10. Prevent duplicate dispatch.
11. Provide status lookup.
12. Add CLI confirmation safeguards.

### Critical rule

A timeout after dispatch must produce:

```text
TimeoutWithUnknownOutcome
```

It must not automatically retry or report definitive failure.

### Tests

* successful payment;
* expired invoice;
* already-paid invoice;
* insufficient funds;
* insufficient liquidity;
* fee-limit failure;
* duplicate request;
* conflicting idempotency request;
* timeout before dispatch;
* timeout after dispatch;
* restart during payment;
* eventual reconciliation.

### Required review gate

Review every code path capable of dispatching payment.

Review idempotency atomicity.

Review timeout semantics.

Stop and wait for approval.

---

## PHASE 7 — Peer and channel read operations

### Objective

Expose peer and channel visibility before channel mutations.

### Tasks

1. List peers.
2. List channels.
3. Normalize channel states.
4. Calculate safe aggregate balances.
5. Expose inbound and outbound capacity where available.
6. Mark unavailable metrics explicitly.
7. Expose capability information.
8. Add pagination or bounded response behavior if needed.
9. Add CLI inspection commands.

### Tests

* no peers;
* disconnected peer;
* active channel;
* pending channel;
* closed channel;
* unavailable balance field;
* large response;
* unknown upstream enum.

### Required review gate

Validate calculations against LDK Server outputs.

Avoid presenting estimated values as exact.

Stop and wait for approval.

---

## PHASE 8 — Peer and channel mutations

### Objective

Add restricted peer and channel management.

### Tasks

Subject to upstream support:

1. Connect peer.
2. Disconnect peer.
3. Open channel.
4. Cooperative close.
5. Force close only after separate safety review.
6. Add idempotency for channel mutations.
7. Validate public keys and socket addresses.
8. Mitigate SSRF and unsafe address targets.
9. Enforce configurable channel limits.
10. Enforce network and mainnet guard.
11. Record operational audit events.

### SSRF and address policy

Design an explicit peer-address policy.

Consider restrictions on:

* loopback;
* private address ranges;
* link-local ranges;
* metadata-service addresses;
* DNS rebinding;
* Tor addresses;
* I2P addresses;
* unresolved hostnames.

Do not block legitimate Lightning use blindly. Make policy configurable and documented.

### Tests

* valid peer connection;
* invalid public key;
* invalid address;
* restricted address;
* duplicate connection;
* open channel;
* insufficient funds;
* conflicting idempotency request;
* backend disconnect during channel open;
* restart and reconciliation.

### Required review gate

Perform a dedicated security review.

Do not implement force close unless approved separately.

Stop and wait for approval.

---

## PHASE 9 — Public gateway service

### Objective

Expose the stable gateway API as a hardened service.

### Tasks

1. Implement gRPC server.
2. Add authentication.
3. Add authorization.
4. Add request limits.
5. Add concurrency limits.
6. Add deadlines.
7. Add health endpoints.
8. Add metrics.
9. Add graceful shutdown.
10. Add API version negotiation.
11. Add reflection only when safe and explicitly configured.
12. Generate client documentation.

### Tests

* unauthenticated call;
* unauthorized call;
* authorized read;
* authorized mutation;
* oversized request;
* excessive concurrency;
* deadline exceeded;
* graceful shutdown;
* incompatible client version.

### Required review gate

Run API security review.

Run compatibility tests.

Inspect exposed method list.

Stop and wait for approval.

---

## PHASE 10 — C# gateway client

### Objective

Create a small, well-tested .NET client for the gateway.

### Tasks

1. Generate or implement typed client.
2. Configure secure connection.
3. Implement cancellation.
4. Translate gateway errors into stable C# errors.
5. Add capability handling.
6. Add idempotency support.
7. Add package metadata.
8. Add tests against a mock gateway.
9. Add live integration tests.

### Constraint

Do not reference BTCPay internals yet.

This phase produces a reusable .NET client.

### Required review gate

Review public .NET API.

Review packaging.

Run tests.

Stop and wait for approval.

---

## PHASE 11 — BTCPayServer.Lightning adapter

### Objective

Integrate the gateway with BTCPay’s Lightning abstraction.

### Tasks

After inspecting current upstream interfaces:

1. Implement the required Lightning client interface.
2. Add connection-string parsing.
3. Map:

   * node info;
   * invoice creation;
   * invoice lookup;
   * invoice listening or reconciliation;
   * outgoing payment;
   * payment status;
   * supported extensions.
4. Preserve cancellation.
5. Normalize unsupported capabilities.
6. Add tests matching existing backend test conventions.
7. Avoid backend-specific behavior in BTCPay core.
8. Document any upstream interface limitations.

### Important

Do not modify BTCPay core merely to make compilation easier.

Any proposed core change must be:

* minimal;
* backend-neutral;
* documented;
* independently testable;
* suitable for upstream discussion.

### Required review gate

Run BTCPay-specific tests.

Compare behavior with existing Lightning backends.

Review whether upstream changes are truly necessary.

Stop and wait for approval.

---

## PHASE 12 — Minimal BTCPay configuration plugin

### Objective

Allow administrators to configure and diagnose the gateway safely.

### Views

1. Connection configuration.
2. Authentication configuration.
3. Backend health.
4. Network information.
5. Capability report.
6. Experimental warning.
7. Connection test.
8. Troubleshooting information.

### Security

* never display secrets after saving;
* use BTCPay authorization;
* use anti-forgery protection;
* validate all configuration;
* redact logs;
* separate read and modify permissions where possible.

### Required review gate

Run plugin tests.

Review permissions.

Review screenshots and accessibility.

Stop and wait for approval.

---

## PHASE 13 — BTCPay Lightning wallet interface

### Objective

Provide a capability-aware operational UI.

### Pages

#### Overview

Display:

* node ID;
* network;
* backend health;
* on-chain balance;
* Lightning balance;
* inbound capacity;
* outbound capacity;
* active channels;
* pending channels;
* peers;
* reconciliation warnings.

#### Send

Display decoded invoice information before payment:

* destination;
* amount;
* description;
* expiry;
* network;
* fee limit;
* capability warnings.

Require explicit confirmation.

#### Peers

Allow:

* list;
* connect;
* disconnect if supported.

#### Channels

Allow:

* list;
* inspect;
* open;
* cooperative close if supported.

Do not expose force close in the initial UI.

### UI rules

* use BTCPay-native components;
* no custom SPA framework;
* accessible forms;
* clear unsupported states;
* no false precision;
* no optimistic success before authoritative result;
* permission-aware actions.

### Required review gate

Perform manual UI walkthrough.

Run authorization tests.

Capture screenshots.

Stop and wait for approval.

---

## PHASE 14 — Docker and reproducible regtest environment

### Objective

Make the full system reproducible.

### Environment

Include:

* Bitcoin Core regtest;
* LDK Server node A;
* second Lightning node;
* BTCPay LDK Gateway;
* BTCPay Server;
* required database services;
* deterministic test orchestration.

### Tasks

1. Create Compose files.
2. Add health checks.
3. Add persistent volumes.
4. Add safe secret generation for development.
5. Add bootstrap scripts.
6. Add channel-creation helper.
7. Add invoice-payment demonstration.
8. Add teardown and reset commands.
9. Document resource requirements.
10. Pin compatible image or commit versions.

### Required review gate

Test from a clean machine or clean CI worker.

Follow documentation exactly.

Fix undocumented manual steps.

Stop and wait for approval.

---

## PHASE 15 — End-to-end reliability suite

### Objective

Prove complete payment behavior across the stack.

### Required scenarios

1. BTCPay creates invoice through gateway.
2. External node pays invoice.
3. BTCPay recognizes settlement.
4. BTCPay sends outgoing payment.
5. Gateway restarts before settlement.
6. Gateway restarts during outgoing payment.
7. LDK Server restarts.
8. Bitcoin Core restarts.
9. Transport is interrupted.
10. Notification is duplicated.
11. notification is missed and polling recovers.
12. wrong network is configured.
13. authentication certificate is invalid.
14. payment request is duplicated.
15. unsupported capability is requested.

### Required review gate

Produce a test matrix with evidence.

Identify flaky tests.

Do not hide intermittent failure through excessive retries.

Stop and wait for approval.

---

## PHASE 16 — Security hardening

### Objective

Perform an adversarial review before any mainnet experimentation.

### Tasks

1. Complete threat model.
2. Audit authentication.
3. Audit authorization.
4. Audit idempotency.
5. Audit unknown payment outcomes.
6. Audit secret handling.
7. Audit logs.
8. Audit database permissions.
9. Audit peer-address validation.
10. Audit dependency risks.
11. Add fuzzing for parsers and mappings where valuable.
12. Add malformed protobuf tests.
13. Add rate and size limits.
14. Run dependency audits.
15. Document security contact and disclosure process.

### Required review gate

Create `docs/phases/phase-16-security-report.md`.

List:

* findings;
* severity;
* remediation;
* accepted risks;
* deferred risks;
* mainnet blockers.

Stop and wait for approval.

---

## PHASE 17 — Compatibility and upgrade strategy

### Objective

Prepare for upstream LDK Server API instability.

### Tasks

1. Record supported LDK Server versions.
2. Add API compatibility checks.
3. Fail clearly on unsupported versions.
4. Create versioned adapters if required.
5. Add compatibility CI against selected upstream commits or releases.
6. Document upgrade procedure.
7. Document rollback limitations.
8. Protect gateway public API from unnecessary upstream changes.
9. Add deprecation policy.
10. Add migration policy.

### Required review gate

Simulate an incompatible backend.

Verify actionable failure messages.

Stop and wait for approval.

---

## PHASE 18 — Operational readiness

### Objective

Prepare maintainers and operators to run the service responsibly.

### Documentation

Create:

* installation guide;
* regtest guide;
* signet guide;
* configuration reference;
* authentication guide;
* certificate rotation guide;
* backup guide;
* recovery guide;
* monitoring guide;
* troubleshooting guide;
* upgrade guide;
* compatibility matrix;
* incident-response guide;
* known-limitations guide;
* mainnet-readiness checklist.

### Operational tests

* clean install;
* upgrade;
* rollback where supported;
* backup and restore of gateway state;
* certificate rotation;
* degraded backend;
* disk-full behavior;
* read-only filesystem behavior;
* controlled shutdown.

### Required review gate

Have the documentation treated as executable instructions.

Stop and wait for approval.

---

## PHASE 19 — Upstream contribution preparation

### Objective

Separate integration-specific work from reusable upstream improvements.

### Tasks

Identify focused upstream contributions for:

* LDK Server;
* LDK Node;
* BTCPayServer.Lightning;
* BTCPay Server;
* BTCPay Docker.

Each proposed contribution must be small and independently reviewable.

Potential proposals may include:

* capability discovery;
* richer payment-state reporting;
* event replay or reconciliation support;
* idempotent mutation support;
* liquidity reporting;
* backend-neutral BTCPay capabilities;
* LDK Server Docker integration;
* documentation examples.

Do not open a large multi-project PR.

Prepare:

* design summaries;
* compatibility evidence;
* tests;
* rationale;
* migration impact;
* alternatives considered.

### Required review gate

Review every proposed upstream change for minimality.

Stop and wait for approval before opening PRs.

---

## PHASE 20 — Release preparation

### Objective

Prepare an experimental public release.

### Tasks

1. Confirm license compatibility.
2. Create release checklist.
3. Generate changelog.
4. Create signed release artifacts where infrastructure permits.
5. Publish container provenance and checksums.
6. Generate SBOM.
7. Document supported platforms.
8. Mark experimental status clearly.
9. Tag an initial pre-release such as `v0.1.0-alpha.1`.
10. Create contributor roadmap.

### Release status

The first release must be described as:

```text
Experimental
Regtest and signet recommended
Mainnet disabled by default
LDK Server API compatibility subject to change
Not independently security audited
```

### Required review gate

Do not publish until all release checks pass.

Stop and request final approval.

---

# 12. Explicitly deferred features

Do not include these in the initial implementation unless separately approved:

* embedded Rust FFI inside BTCPay;
* direct private-key management;
* seed generation UI;
* automated force closing;
* automated liquidity purchasing;
* LSPS1 or LSPS2 policy automation;
* channel rebalancing;
* autopilot;
* multi-node clustering;
* high availability;
* custodial multi-user balances;
* accounting;
* tax reporting;
* full transaction-history UI;
* mobile application;
* Nostr Wallet Connect;
* MCP integration;
* AI-driven payment decisions;
* automatic mainnet activation.

Record these in the backlog.

---

# 13. Documentation standards

Every significant architectural decision must have an ADR containing:

* context;
* decision;
* alternatives;
* consequences;
* security impact;
* compatibility impact;
* reversal strategy.

Each phase report must include:

```text
Phase:
Status:
Date:
Upstream commits inspected:
Files changed:
Features completed:
Tests added:
Commands run:
Test results:
Security considerations:
Known limitations:
Unresolved questions:
Risks:
Recommended next phase:
Approval required:
```

---

# 14. Commit and pull-request discipline

Use small, intentional commits.

Preferred commit structure:

```text
chore:
docs:
feat:
fix:
test:
refactor:
security:
ci:
```

Do not mix:

* formatting and behavior;
* generated protobuf updates and unrelated code;
* refactoring and new features;
* upstream vendoring and application logic;
* multiple phases.

Each PR should explain:

* problem;
* scope;
* architecture;
* security impact;
* tests;
* screenshots where applicable;
* compatibility;
* limitations;
* follow-up work.

---

# 15. Anti-hallucination requirements

Before writing code against any external interface:

1. Locate the actual source definition.
2. Record its repository and commit.
3. Confirm method name.
4. Confirm request type.
5. Confirm response type.
6. Confirm error behavior.
7. Confirm authentication requirements.
8. Confirm whether it is stable.
9. Add the evidence to the phase report.

Never:

* guess protobuf method names;
* guess BTCPay interfaces;
* invent a capability;
* assume event replay exists;
* assume a payment timeout means failure;
* assume LDK Server is production-ready;
* claim an upstream project supports the gateway;
* claim maintainers approved an architecture without evidence.

When uncertain:

* stop;
* document uncertainty;
* inspect source;
* create a minimal experiment;
* report findings.

---

# 16. Initial execution instruction

Begin with **Phase 0 only**.

Do not scaffold the full production codebase yet.

Perform repository and ecosystem reconnaissance, produce the required compatibility matrix and architecture decision record, and then stop.

At the end of Phase 0, return:

1. executive summary;
2. verified BTCPay integration interfaces;
3. verified LDK Server RPC inventory;
4. exact operation compatibility matrix;
5. authentication findings;
6. event and reconciliation findings;
7. identified blockers;
8. proposed final repository structure;
9. recommended adjustments to later phases;
10. maintainer questions;
11. a clear statement that no Phase 1 work has begun.

Wait for explicit approval before proceeding.
