FROM rust:1.94-slim AS builder 

WORKDIR /app

RUN apt-get update && apt-get install -y musl-tools && rm -rf /var/lib/apt/lists/*
RUN rustup target add x86_64-unknown-linux-musl

COPY Cargo.toml Cargo.lock ./

RUN mkdir src && echo "fn main() {}" > src/main.rs
RUN RUSTFLAGS="-C target-feature=+crt-static" \
    cargo build --release --target x86_64-unknown-linux-musl
RUN rm -f target/x86_64-unknown-linux-musl/release/deps/gam*

COPY src ./src
COPY migrations ./migrations
RUN RUSTFLAGS="-C target-feature=+crt-static" \
    cargo build --release --target x86_64-unknown-linux-musl

RUN mkdir -p /data && chown 65532:65532 /data

FROM gcr.io/distroless/static-debian12 AS runtime

COPY --from=builder /app/target/x86_64-unknown-linux-musl/release/gam /gam
COPY --from=builder /app/target/x86_64-unknown-linux-musl/release/healthcheck /healthcheck
COPY --from=builder /data /data

EXPOSE 5000
USER nonroot
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 CMD ["/healthcheck"]
CMD ["/gam"]
