# syntax=docker/dockerfile:1

ARG RUST_VERSION=1.97
ARG DEBIAN_VERSION=bookworm-slim
ARG STYRENE_WORK_REVISION=b7034d1d8839b8318f5f4cbf2992b6a916ec01c8

FROM rust:${RUST_VERSION}-bookworm AS builder
ARG STYRENE_WORK_REVISION
WORKDIR /build

RUN git clone --filter=blob:none https://github.com/styrene-lab/styrene-work.git /styrene-work \
    && git -C /styrene-work checkout --detach "${STYRENE_WORK_REVISION}"

COPY Cargo.toml Cargo.lock ./
COPY crates/styrene-forge/Cargo.toml crates/styrene-forge/Cargo.toml
COPY crates/scribe/Cargo.toml crates/scribe/Cargo.toml
COPY crates/scribe-agent/Cargo.toml crates/scribe-agent/Cargo.toml
COPY crates/styrene-forge/src crates/styrene-forge/src
COPY crates/scribe/src crates/scribe/src
COPY crates/scribe/web crates/scribe/web
COPY crates/scribe/migrations crates/scribe/migrations
COPY crates/scribe-agent/src crates/scribe-agent/src

RUN cargo build --locked --release --package scribe-agent

FROM debian:${DEBIAN_VERSION} AS runtime

ARG VERSION=0.1.0
ARG REVISION=unknown
LABEL org.opencontainers.image.title="Scribe" \
      org.opencontainers.image.description="Forge-aware work projection and reconciliation service" \
      org.opencontainers.image.version="${VERSION}" \
      org.opencontainers.image.revision="${REVISION}" \
      org.opencontainers.image.source="https://github.com/styrene-lab/scribe" \
      org.opencontainers.image.licenses="MIT"

RUN apt-get update \
    && apt-get install --yes --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --gid 10001 scribe \
    && useradd --uid 10001 --gid scribe --no-create-home --home-dir /nonexistent --shell /usr/sbin/nologin scribe

COPY --from=builder --chown=scribe:scribe /build/target/release/scribe-agent /usr/local/bin/scribe-agent

USER 10001:10001
EXPOSE 3000

ENTRYPOINT ["/usr/local/bin/scribe-agent"]
CMD ["serve", "--listen", "0.0.0.0:3000"]
