<p align="center">
  <img src=".github/banner.svg" alt="plan0 — planning" width="100%">
</p>

<p align="center">
  <img src="https://img.shields.io/badge/planning-b45309?style=flat-square&labelColor=b45309" alt="planning">&nbsp;
  <img src="https://img.shields.io/badge/license-MPL--2.0-2563eb?style=flat-square" alt="MPL-2.0">&nbsp;
  <img src="https://img.shields.io/badge/deploy-self--hosted-16a34a?style=flat-square" alt="self-hosted">&nbsp;
  <img src="https://img.shields.io/badge/stack-Rust%20·%20React-475569?style=flat-square" alt="Rust · React">&nbsp;
  <a href="https://github.com/forkable-co/suite"><img src="https://img.shields.io/badge/%E2%AC%A2%20forkable%20suite-b45309?style=flat-square&labelColor=0b1020" alt="part of the forkable suite"></a>
</p>

A permission-first, multi-tenant **work & project hub for NGOs** — built in Rust
for speed and security. The differentiator is NGO-grade access governance
(granular permissions, private areas, member groups, scoped guest sharing) that
comparable tools paywall or omit, free and self-hostable on a cheap box.

See [`docs/ngo-tooling-brief.md`](docs/ngo-tooling-brief.md) for the product
brief and [`docs/tech-architecture.md`](docs/tech-architecture.md) for the
architecture and upstream-component map.

## Status — skeleton

- Axum HTTP server + SQLx/Postgres.
- **Multi-tenancy via Postgres row-level security** (`app.tenant_id` set per
  request as a transaction-local; fail-closed).
- **Embedded Zanzibar-style ReBAC authorizer** (the core wedge) in
  `crates/server/src/authz/`: direct relations + `parent` inheritance + group
  usersets. Pure engine unit-tested (inheritance, nested groups, guest-scoping,
  tenant isolation, fail-closed). **Postgres-backed `PgAuthz`** loads a tenant's
  tuples under RLS and evaluates them with the same engine
  (`migrations/0002_authz.sql`); an ignored integration test exercises it
  end-to-end against Postgres as the non-superuser role.
- **Authentication**: argon2 password signup/login, session cookie carrying the
  user + active tenant (`/v1/auth/signup|login|logout|me`). Login discovers the
  user's tenant via a self-membership RLS policy (`migrations/0003`).
- **Authorization live on requests**:
  - `POST /v1/spaces` (needs org `manage`) writes `parent`/`owner` tuples;
    `GET /v1/spaces` returns only spaces the caller may `view`.
  - `POST /v1/spaces/{id}/pages` (needs space `edit`) writes the `page#parent`
    tuple; `GET …/pages` filters by page `view`.
  - `GET|POST|DELETE /v1/grants` — grant/revoke a relation to a user on an
    object (needs `manage`): the mechanism for teams and scoped guests.
  - An ignored HTTP integration test proves the whole flow end-to-end
    (401 unauthenticated → signup → space → page → grant → revoke).
- **OpenAPI spec** (utoipa) served at `/api-docs/openapi.json`;
  `plan0-server --dump-openapi` emits it with no DB, for frontend client codegen.
- **Web app** (`web/`): React + Vite SPA with a **typed client generated** from
  the OpenAPI spec (openapi-typescript + openapi-fetch) — login, spaces, pages.
  Page bodies are edited in a **TipTap** editor (markdown round-trip) and rendered
  with **react-markdown**. `pnpm dev` with the backend on :8080 (Vite proxies the
  API). See `web/README.md`.

## Dev quickstart

```sh
docker compose up -d        # Postgres 18 on localhost:5432
cp .env.example .env
cargo run -p plan0-server   # migrations run on startup; serves on :8080
```

```sh
curl localhost:8080/health
```

## Self-host (Docker)

One host, three containers (Postgres + server + nginx-served web):

```sh
docker compose -f deploy/docker-compose.prod.yml up -d --build
# then open http://localhost:8080
```

Set `SECURE_COOKIES=1` and terminate HTTPS in front of it for production. The
server image embeds its migrations and runs them on startup. See `deploy/`.

## Security note — the app connects as a non-superuser role

Postgres **superusers and `BYPASSRLS` roles skip row-level security entirely**,
so tenant isolation only holds when the application connects as an ordinary
`NOSUPERUSER` role. The `docker compose` init script creates **`plan0_app`**
(non-superuser) and `.env.example` points `DATABASE_URL` at it, so RLS is
enforced. The superuser (`plan0`) is used only for container admin. A later
hardening step splits DDL (a migrate role) from DML (a runtime role) for least
privilege. RLS isolation is verified both directly and through the authorizer's
ignored integration test.

## Layout

```
crates/server/        Axum API (binary crate `plan0-server`)
  src/                main, config, error, authz (the wedge), routes
  migrations/         SQL migrations (tenancy + RLS)
docs/                 product brief + architecture
```

## Licence

MPL-2.0 (see [`LICENSE`](LICENSE)).

## Part of the forkable suite

`plan0` is one piece of the **[forkable suite](https://github.com/forkable-co/suite)** — a self-hostable alternative to Microsoft&nbsp;365 / Google&nbsp;Workspace, built for NGOs and the social sector. One sign-in (Keycloak), one content plane (file0), your server.

[suite](https://github.com/forkable-co/suite) · [gateway](https://github.com/forkable-co/gateway) · [id0](https://github.com/forkable-co/id0) · [file0](https://github.com/forkable-co/file0) · [word0](https://github.com/forkable-co/word0) · [grid0](https://github.com/forkable-co/grid0) · [pdf0](https://github.com/forkable-co/pdf0) · [type0](https://github.com/forkable-co/type0)
