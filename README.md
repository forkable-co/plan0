# plan0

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
  usersets, behind the `Authorizer` seam. Unit-tested (inheritance, nested
  groups, guest-scoping, tenant isolation, fail-closed). Persistence schema in
  `migrations/0002_authz.sql`; the Postgres-backed tuple store is the next step
  (the engine currently runs over an in-memory store).
- Health check and a demo tenant-scoped `/v1/spaces` endpoint.

## Dev quickstart

```sh
docker compose up -d        # Postgres 18 on localhost:5432
cp .env.example .env
cargo run -p plan0-server   # migrations run on startup; serves on :8080
```

```sh
curl localhost:8080/health
```

## Security note — the app must not connect as a superuser

Postgres **superusers and `BYPASSRLS` roles skip row-level security entirely**,
so tenant isolation only holds when the application connects as an ordinary
`NOSUPERUSER` role. The `docker compose` Postgres uses a superuser for
convenience (migrations/admin); wiring a dedicated non-superuser app role — and
splitting migrate vs runtime credentials — is the first hardening task on the
skeleton. RLS isolation has been verified against such a role (A/B tenants see
only their own rows; unset tenant sees none).

## Layout

```
crates/server/        Axum API (binary crate `plan0-server`)
  src/                main, config, error, authz (the wedge), routes
  migrations/         SQL migrations (tenancy + RLS)
docs/                 product brief + architecture
```

## Licence

MPL-2.0 (see [`LICENSE`](LICENSE)).
