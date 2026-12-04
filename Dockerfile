# syntax=docker/dockerfile:1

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

FROM debian:trixie-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=app /app/target/release/voenix-shop ./voenix-shop
COPY --from=assets /app/public ./public
COPY resources/views ./resources/views
RUN mkdir -p storage/app/public storage/app/private storage/logs

ENV APP_ENV=production \
    SERVER_HOST=0.0.0.0 \
    SERVER_PORT=8000
EXPOSE 8000

CMD ["sh", "-c", "./voenix-shop migrate --force && exec ./voenix-shop"]
