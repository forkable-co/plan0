# plan0 server image — now self-contained: it builds the web SPA, compiles the
# server, and ships a slim runtime with the binary + the built SPA. The server
# serves the SPA from WEB_DIST at runtime (so the suite gateway can load plan0 in
# an iframe), alongside the /v1 API. Migrations are embedded at compile time
# (sqlx::migrate!), so the runtime needs only the binary, the SPA and CA certs.

# --- Stage 1: build the web SPA --------------------------------------------------
FROM node:22-alpine AS web
WORKDIR /app
# Pin pnpm@10 (as the other suite apps do). Bare `corepack enable` would use a
# newer pnpm whose supply-chain default (minimumReleaseAge) rejects a just-published
# dependency and fails the build; pnpm@10 installs it fine.
RUN corepack enable && corepack prepare pnpm@10 --activate && apk add --no-cache git
COPY web/package.json web/pnpm-lock.yaml ./
RUN pnpm install --frozen-lockfile
COPY web/ ./
# Embed the shared 0-i18n catalogs at the pinned rev (web/.0-i18n-ref). Without
# this the build is English-only (ZERO_I18N_DIR unset); releases embed the data.
RUN git clone --quiet https://github.com/forkable-co/0-i18n /0-i18n \
 && git -C /0-i18n checkout --quiet "$(cat .0-i18n-ref)"
ENV ZERO_I18N_DIR=/0-i18n
RUN pnpm build

# --- Stage 2: build the server ---------------------------------------------------
FROM rust:1-bookworm AS build
WORKDIR /app
COPY . .
RUN cargo build --release -p plan0-server

# --- Stage 3: runtime ------------------------------------------------------------
FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY --from=build /app/target/release/plan0-server /usr/local/bin/plan0-server
COPY --from=web   /app/dist /app/web/dist
ENV BIND_ADDR=0.0.0.0:8080 \
    WEB_DIST=/app/web/dist
EXPOSE 8080
CMD ["plan0-server"]
