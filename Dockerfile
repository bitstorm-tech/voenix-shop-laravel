# syntax=docker/dockerfile:1

ARG WORMHOLE_RS_VERSION=0.8.1
ARG WORMHOLE_RS_AMD64_SHA256=bc5f2491fa483237a7f2b194b1083a21c47b76513a72695dc8cefd55602db1a4

FROM node:24-slim AS assets
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci
COPY . .
RUN npm run build

FROM rust:1-trixie AS app
WORKDIR /app
# .cargo/config.toml otherwise puts build artifacts outside the project...
ENV CARGO_BUILD_BUILD_DIR=/app/target
COPY . .
RUN cargo build --release --locked

# Moves files between containers, as when switching over from the old shop; built from source off amd64...
FROM rust:1-trixie AS wormhole
ARG WORMHOLE_RS_VERSION
ARG WORMHOLE_RS_AMD64_SHA256
RUN if [ "$(dpkg --print-architecture)" = "amd64" ]; then \
        curl -fsSL -o /tmp/wormhole-rs.tgz "https://github.com/magic-wormhole/magic-wormhole.rs/releases/download/${WORMHOLE_RS_VERSION}/magic-wormhole-cli-x86_64-unknown-linux-gnu.tgz" \
        && echo "${WORMHOLE_RS_AMD64_SHA256}  /tmp/wormhole-rs.tgz" | sha256sum -c - \
        && tar -xzf /tmp/wormhole-rs.tgz -C /usr/local/bin wormhole-rs; \
    else \
        cargo install --locked --version "${WORMHOLE_RS_VERSION}" --root /usr/local magic-wormhole-cli; \
    fi

FROM debian:trixie-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --user-group --home-dir /app --shell /usr/sbin/nologin app
WORKDIR /app
COPY --from=wormhole /usr/local/bin/wormhole-rs /usr/local/bin/wormhole-rs
RUN ln -s /usr/local/bin/wormhole-rs /usr/local/bin/wormhole
COPY --from=app /app/target/release/voenix-shop ./voenix-shop
COPY --from=assets /app/public ./public
COPY resources/views ./resources/views
COPY lang ./lang
# Baked in with their owner: Docker copies them into an empty volume mounted at storage/app...
RUN mkdir -p storage/app/public storage/app/private storage/app/cache storage/logs \
    && chown -R app:app storage
USER app

ENV APP_ENV=production \
    SERVER_HOST=0.0.0.0 \
    SERVER_PORT=8000
EXPOSE 8000

# The app answers only the host of APP_URL. Worker and scheduler run this image without a server:
# a refused connection (curl exit 7) is healthy there, and in the app only while it starts...
HEALTHCHECK --interval=30s --timeout=5s --start-period=60s --retries=3 \
    CMD host="${APP_URL#*://}"; \
        curl -fsS -m 4 -o /dev/null -H "Host: ${host%%/*}" "http://127.0.0.1:${SERVER_PORT}/api/ready"; \
        status=$?; [ $status -eq 0 ] || [ $status -eq 7 ]

CMD ["sh", "-c", "./voenix-shop migrate --force && exec ./voenix-shop"]
