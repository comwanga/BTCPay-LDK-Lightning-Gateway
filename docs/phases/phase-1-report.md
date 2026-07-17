# Phase 1 completion report

Phase: 1 — Workspace foundation and quality gates

Status: Complete; approval gate reached

Date: 2026-07-17

Approval required: Yes, before any Phase 2 work

## Executive summary

Phase 1 establishes an auditable Rust workspace, governance and security
policies, CI and supply-chain gates, a non-root Docker build skeleton, strict
typed configuration, secret-redaction primitives, and a configuration-checking
CLI. It implements no LDK transport, public RPC, persistence, reconciliation,
or monetary/channel operation.

The safety defaults are stricter than a simple opt-in: Phase 1 accepts only
loopback API addresses and rejects mainnet unconditionally because caller
authentication and the complete mainnet guard do not exist yet.

## Upstream commits inspected

No new upstream interfaces were consumed in Phase 1. The Phase 0 evidence pins
remain the architectural baseline:

- BTCPay Server: `856967c34811e91adfdb6f78958f267f37be8ed4`
- BTCPayServer.Lightning: `98604231c4fdf032a435766a1c79c94e8ccb9487`
- BTCPay plugin template: `ebc4d8891aa5de03cb54edceda566fe5b3110d46`
- BTCPay Docker: `92c7eab8b1f69a84c6396d740b53876781b3870e`
- LDK Server: `0e4434d7083ae9926c73f26e7cd52f00bde44d37`
- LDK Node: `a271ce67e983ad73d684251b15c96e20d0b3ae24`

## Features completed

- Rust 2024 workspace pinned to Rust 1.85.1 with shared package metadata,
  `unsafe_code = "forbid"`, documentation warnings, and strict Clippy policy.
- Eight crate boundaries matching the planned architecture. Phase 1 marker
  types contain no speculative transport or payment behavior.
- Typed TOML configuration with `deny_unknown_fields`, `SocketAddr` parsing,
  regtest default, loopback-only listener, zero-port rejection, and unconditional
  mainnet rejection.
- `SecretString` with private storage, explicit exposure, and redacted `Debug`
  and `Display` implementations.
- Minimal CLI supporting help, version, and `check-config`; it never starts a
  service or prints parsed configuration.
- Locked dependency graph containing only Clap, Serde, Thiserror, TOML, and
  their transitive dependencies.
- Linux required CI and Windows/macOS portability checks.
- Cargo Audit, Cargo Deny, Dependabot, license policy, dual licenses, and
  Conventional Commits policy.
- Non-root multi-stage Dockerfile with no LDK integration, exposed port, secret,
  or mainnet configuration, plus a non-publishing CI image build.
- README, security policy, contribution guide, code of conduct, changelog,
  architecture index, backlog, issue forms, and pull-request template.

## Tests added

- safe empty/default configuration;
- unknown and duplicate TOML keys;
- malformed socket address;
- non-loopback listener rejection;
- mainnet rejection;
- normal and pretty `Debug` secret redaction;
- `Display` secret redaction and explicit exposure;
- CLI subcommand parsing and missing-subcommand behavior.

Ten unit tests pass: six configuration, two secret, and two CLI tests.

## Commands run and results

- `cargo fmt --all --check` — passed.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` — passed.
- `cargo test --workspace --all-features --locked` — passed, 10 tests.
- `cargo doc --workspace --no-deps --all-features --locked` — passed.
- `cargo audit --deny warnings` — passed with no advisories.
- `cargo deny check` — advisories, bans, licenses, and sources passed. It reports
  the intentional warning-level duplicate `winnow` versions internal to TOML.
- `cargo tree --workspace --all-features` — reviewed; no network, TLS, database,
  protobuf, async runtime, or LDK dependencies are present.
- CLI `--help`, `--version`, and example `check-config` — passed.
- `docker build --tag btcpay-ldk-gateway:phase1 .` — not executed because the
  installed Docker CLI could not reach a running Docker Desktop Linux daemon.
  The Dockerfile was reviewed statically and its Linux build is enforced in CI.
- `git diff --check` and documentation whitespace/link checks — passed.

## Dependency and generated-file review

`Cargo.lock` is the only generated source-controlled artifact. It resolves 36
packages (44 dependency entries in Cargo Audit's platform-expanded scan). Two
`winnow` versions originate inside the selected `toml` release; Cargo Deny keeps
multiple versions at warning level so future dependency growth stays visible.
There are no generated protobuf, bindings, certificates, keys, databases, or
vendored upstream sources. Build and Rustdoc output remain ignored under
`target/`.

## Security considerations

- No secret is serialized or included in formatting output; access requires an
  explicit method call.
- Unknown configuration keys fail closed.
- Remote control binding and mainnet cannot be enabled in this phase.
- The Docker runtime uses an unprivileged user and exposes no port.
- CI permissions are read-only and supply-chain tools are version-pinned.
- This phase does not implement authentication; loopback restriction is a
  temporary containment measure, not an authentication substitute.

## Known limitations and unresolved questions

- Docker build verification awaits an available Linux Docker daemon.
- Windows and macOS checks are configured but have not run locally.
- Container base images and GitHub Actions use version tags rather than immutable
  digests/commit SHAs; provenance hardening remains required before release.
- `SecretString` redacts formatting but does not yet guarantee memory zeroization.
  Select and review a zeroization strategy when real credentials enter config.
- The published repository URL in workspace metadata must be confirmed before
  the first release.
- The minimum supported Rust version is pinned and compiled in CI configuration;
  broader MSRV compatibility is not yet independently exercised locally.

## Risks

The main Phase 1 risks are assuming CI portability before hosted jobs run,
mistaking loopback for a final trust boundary, allowing dependency-policy
warnings to accumulate, and treating the Docker skeleton as deployment-ready.

## Recommended next phase

Phase 2 — domain model and public contracts, only after explicit human approval.

**No Phase 2 work has begun. No monetary operation or LDK integration exists.**
