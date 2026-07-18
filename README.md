# BTCPay LDK Lightning Gateway

An experimental integration boundary intended to let BTCPay Server communicate
with an LDK Server Lightning node without coupling BTCPay directly to LDK
Server's evolving API.

> [!WARNING]
> This project is pre-release and is not ready for production or real funds.
> Use regtest for development. Signet support is experimental. Mainnet is
> rejected by Phase 1 configuration and must remain disabled until a later, explicit security
> and release-readiness gate. The project has not been independently audited.

## Status

Phase 4 establishes durable gateway operational state and idempotency. The
read-only LDK transport and administrative diagnostics are implemented. Monetary
mutations, production deployment, and a stable public API are not implemented or
promised. Upstream LDK Server compatibility is revision-specific.

The approved architecture is a standalone Rust gateway exposing a versioned API
to a thin BTCPay adapter. LDK protobuf types stay behind a private transport
boundary. See the [architecture index](docs/architecture/README.md) and
[ADR 0001](docs/decisions/0001-integration-boundary.md).

## Safety model

- Regtest is the default development network.
- Signet is experimental; mainnet is disabled by default.
- Credentials and private keys must never be logged or returned by APIs.
- Authenticated transport must never be silently downgraded.
- A timeout is not proof that a payment failed.
- Monetary mutations must not be retried without idempotency protection.
- The gateway SQLite database is operational state, not an LDK wallet backup.

These constraints describe project policy, not completed functionality.

## Repository guide

- `crates/`: Rust gateway components
- `integrations/btcpay/`: planned C# BTCPay integration
- `proto/`: planned gateway-owned API contracts
- `deployments/`: deployment skeletons and, later, reproducible regtest assets
- `docs/architecture/`: architecture overview and ecosystem boundaries
- `docs/decisions/`: architecture decision records
- `docs/phases/`: phase completion evidence

## Development

Follow [CONTRIBUTING.md](CONTRIBUTING.md). The authoritative commands and
toolchain are defined by the workspace and CI configuration introduced in Phase
1. Do not treat a successful build alone as evidence of monetary correctness.

The current executable provides configuration validation and authenticated
read-only LDK diagnostics; it does not start a public service:

```shell
cargo run --locked --bin btcpay-ldk-gateway -- \
  check-config --config gateway.example.toml
```

## Security

Do not report vulnerabilities in a public issue. Follow
[SECURITY.md](SECURITY.md). This experimental status does not reduce the need to
handle suspected security defects responsibly.

## License

Licensed under either the [Apache License, Version 2.0](LICENSE-APACHE) or the
[MIT License](LICENSE-MIT), at your option.
