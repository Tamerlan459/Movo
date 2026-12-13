FROM rust:1-bookworm AS builder
WORKDIR /app

COPY Cargo.toml ./
COPY src ./src
COPY migrations ./migrations
RUN cargo build --release \
    && cargo install --locked --git https://github.com/chatmail/core deltachat-rpc-server --root /install

FROM debian:bookworm-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --create-home movo
WORKDIR /app
COPY --from=builder /app/target/release/movo-api /usr/local/bin/movo-api
COPY --from=builder /install/bin/deltachat-rpc-server /usr/local/bin/deltachat-rpc-server
ENV CHATMAIL_RPC_BIN=/usr/local/bin/deltachat-rpc-server
COPY --from=builder /app/migrations ./migrations
ENV BIND_ADDR=0.0.0.0:8080
EXPOSE 8080
USER 10001:10001
CMD ["movo-api"]
