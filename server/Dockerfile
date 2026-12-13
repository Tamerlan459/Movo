FROM rust:1-bookworm AS builder
WORKDIR /app

RUN apt-get update \
    && apt-get install -y --no-install-recommends curl ca-certificates \
    && rm -rf /var/lib/apt/lists/*

COPY Cargo.toml ./
COPY src ./src
COPY migrations ./migrations
RUN cargo build --release

ARG TARGETARCH
ARG CHATMAIL_VERSION=v2.68.0
RUN mkdir -p /install/bin \
    && case "$TARGETARCH" in \
        amd64) asset="deltachat-rpc-server-x86_64-linux"; checksum="bf1b10a1656d10b69325b2a8efadc329c9ecea5190ee4e5350d996bd7c65e7ec" ;; \
        arm64) asset="deltachat-rpc-server-aarch64-linux"; checksum="c424a42de601f2a60aa05e4c2cfee4c02ed9c88e19e623973d0460c14fe64252" ;; \
        *) echo "Unsupported target architecture: $TARGETARCH" >&2; exit 1 ;; \
    esac \
    && curl --fail --location --silent --show-error "https://github.com/chatmail/core/releases/download/${CHATMAIL_VERSION}/${asset}" -o /install/bin/deltachat-rpc-server \
    && echo "${checksum}  /install/bin/deltachat-rpc-server" | sha256sum --check - \
    && chmod 0755 /install/bin/deltachat-rpc-server

FROM debian:bookworm-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --create-home movo \
    && mkdir -p /var/lib/movo/chatmail \
    && chown -R 10001:10001 /var/lib/movo
WORKDIR /app
COPY --from=builder /app/target/release/movo-api /usr/local/bin/movo-api
COPY --from=builder /install/bin/deltachat-rpc-server /usr/local/bin/deltachat-rpc-server
COPY --from=builder /app/migrations ./migrations
ENV CHATMAIL_RPC_BIN=/usr/local/bin/deltachat-rpc-server
ENV DC_ACCOUNTS_PATH=/var/lib/movo/chatmail
ENV BIND_ADDR=0.0.0.0:8080
EXPOSE 8080
USER 10001:10001
CMD ["movo-api"]
