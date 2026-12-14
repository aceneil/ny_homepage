# syntax=docker/dockerfile:1

FROM rust:1-slim-bookworm AS builder
WORKDIR /build

COPY Cargo.toml Cargo.lock ./
COPY src ./src

# 使用国内稀疏索引镜像，加速 crates.io 依赖下载
RUN mkdir -p /build/.cargo \
    && printf '%s\n' \
       '[source.crates-io]' \
       'replace-with = "rsproxy-sparse"' \
       '[source.rsproxy-sparse]' \
       'registry = "sparse+https://rsproxy.cn/index/"' \
       > /build/.cargo/config.toml

RUN cargo build --release --locked

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl openssh-client \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY --from=builder /build/target/release/homepage-backend /usr/local/bin/homepage-backend
COPY config ./config

ENV HOMEPAGE_DATA_DIR=/data \
    HOMEPAGE_HOST=0.0.0.0 \
    HOMEPAGE_PORT=1103 \
    RUST_LOG=homepage_backend=info,tower_http=info

EXPOSE 1103
CMD ["homepage-backend", "/app/config/config.toml"]
