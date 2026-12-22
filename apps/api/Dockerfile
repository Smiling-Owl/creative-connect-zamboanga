# syntax=docker/dockerfile:1

FROM rust:1-bookworm AS builder
WORKDIR /app

COPY Cargo.toml Cargo.lock* ./
COPY migrations ./migrations
COPY src ./src

RUN cargo build --release --bin junto-api --bin seed --bin bootstrap_admin

FROM debian:bookworm-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --create-home --uid 10001 junto

WORKDIR /app
COPY --from=builder /app/target/release/junto-api /usr/local/bin/junto-api
COPY --from=builder /app/target/release/seed /usr/local/bin/junto-seed
COPY --from=builder /app/target/release/bootstrap_admin /usr/local/bin/bootstrap_admin
COPY --from=builder /app/migrations ./migrations

RUN mkdir -p /var/lib/junto/uploads && chown -R junto:junto /app /var/lib/junto

USER junto
ENV API_BIND_ADDR=0.0.0.0:8080
ENV UPLOAD_LOCAL_DIR=/var/lib/junto/uploads
EXPOSE 8080

HEALTHCHECK --interval=15s --timeout=5s --start-period=15s --retries=3 \
    CMD curl -sf http://127.0.0.1:8080/api/v1/health || exit 1

CMD ["junto-api"]
