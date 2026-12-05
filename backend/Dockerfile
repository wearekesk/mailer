# syntax=docker/dockerfile:1.7
# Mailer backend: Rust (Poem + async-graphql + SeaORM), static musl binary.

# ─── Build ───────────────────────────────────────────────────────────────────
FROM rust:1-alpine AS builder
WORKDIR /build
RUN apk add --no-cache musl-dev

# Cache dependencies separately from sources.
COPY Cargo.toml Cargo.lock ./
RUN mkdir -p src \
 && echo 'fn main() {}' > src/main.rs \
 && echo '' > src/lib.rs \
 && cargo build --release --bin mailer \
 && rm -rf src target/release/.fingerprint/mailer-*

COPY src ./src
# Bump mtimes so cargo rebuilds the crate instead of reusing the dummy build.
RUN touch src/main.rs src/lib.rs && cargo build --release --bin mailer

# ─── Runtime ─────────────────────────────────────────────────────────────────
FROM alpine:3
WORKDIR /app
RUN apk add --no-cache ca-certificates tzdata \
 && addgroup -S -g 10001 mailer && adduser -S -u 10001 -G mailer mailer \
 && mkdir -p /app/uploads /app/data \
 && chown -R mailer:mailer /app

COPY --from=builder /build/target/release/mailer /usr/local/bin/mailer

ENV BIND_ADDR=0.0.0.0:8080 \
    UPLOADS_DIR=/app/uploads \
    GEOIP_DB=/app/data/GeoLite2-Country.mmdb \
    RUST_LOG=info,sqlx=warn,sea_orm=warn

USER 10001:10001
EXPOSE 8080
# Brand logos, media and attachments; optional GeoLite2 database.
VOLUME ["/app/uploads", "/app/data"]

HEALTHCHECK --interval=15s --timeout=3s --start-period=20s --retries=5 \
  CMD wget -qO- http://127.0.0.1:8080/healthz >/dev/null || exit 1

CMD ["/usr/local/bin/mailer"]
