FROM rust:1-bookworm AS builder

WORKDIR /app

COPY Cargo.toml rustfmt.toml ./
COPY crates ./crates
COPY apps/api ./apps/api
COPY apps/desktop/src-tauri/Cargo.toml ./apps/desktop/src-tauri/Cargo.toml

# Stub binary so Cargo workspace parses without copying desktop frontend assets.
RUN mkdir -p apps/desktop/src-tauri/src && echo "fn main() {}" > apps/desktop/src-tauri/src/main.rs

RUN cargo build --release -p didonate-api

FROM debian:bookworm-slim

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*

COPY --from=builder /app/target/release/didonate-api /usr/local/bin/didonate-api

EXPOSE 3111

CMD ["didonate-api"]
