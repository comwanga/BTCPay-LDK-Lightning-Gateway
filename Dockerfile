# syntax=docker/dockerfile:1.7
FROM rust:1.97.1-bookworm AS builder
WORKDIR /src

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY proto ./proto

RUN cargo build --locked --release --workspace

FROM debian:bookworm-slim AS runtime
RUN useradd --system --uid 10001 --create-home gateway
COPY --from=builder /src/target/release/btcpay-ldk-gateway /usr/local/bin/btcpay-ldk-gateway
USER gateway
WORKDIR /home/gateway

ENTRYPOINT ["/usr/local/bin/btcpay-ldk-gateway"]
