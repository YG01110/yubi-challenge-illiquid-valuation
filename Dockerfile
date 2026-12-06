FROM rust:1.82-slim AS builder
WORKDIR /app
COPY Cargo.toml ./
COPY src ./src
COPY tests ./tests
RUN cargo build --release && cargo test --release

FROM debian:bookworm-slim
WORKDIR /app
COPY --from=builder /app/target/release/yubi-challenge-illiquid-valuation /usr/local/bin/valuation-engine
CMD ["valuation-engine"]
