FROM rust:1.94-slim AS builder 

WORKDIR /app

COPY Cargo.toml Cargo.lock ./

RUN mkdir src && echo "fn main() {}" > src/main.rs
RUN cargo build --release
RUN rm -f target/release/deps/gam*

COPY src ./src
COPY migrations ./migrations
RUN cargo build --release
RUN ls -la /app/target/release/ | grep gam || true

FROM debian:bookworm-slim AS runtime

WORKDIR /app

RUN apt-get update && apt-get install -y \
    ca-certificates \
    libssl3 \
    && rm -rf /var/lib/apt/lists/*

COPY --from=builder /app/target/release/gam .

EXPOSE 5000

CMD ["./gam"]
