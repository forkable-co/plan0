# Technical architecture & upstream components (v0.1)

> **Decision:** greenfield, **Rust**, built for **speed and security**. We are
> *not* forking an existing app. We assemble proven upstream Rust components
> around our own **permission-first, multi-tenant** core (the wedge from the
> [product brief](./ngo-tooling-brief.md)).

## Design principles

1. **Single static binary + Postgres** for the self-host target — this *is* the
   "light/cheap to self-host" differentiator. (Contrast Plane's ~11 services.)
2. **Multi-tenant from day one**, enforced in the database, not just the app.
3. **Authorization is a first-class subsystem**, not an afterthought — it's the
   product's whole reason to exist.
4. **Security by construction:** memory-safe core, DB-enforced isolation,
   passkeys, least-privilege, audited.

## Upstream components (layer → recommendation)

| Layer | Recommendation | Why / notes | Alternatives |
|---|---|---|---|
| HTTP/API | **Axum** (Tokio + Tower) | Fast, secure, great middleware ecosystem | Actix-web |
| Runtime | **Tokio** | Standard async runtime | — |
| DB access | **SQLx** (async, compile-time-checked SQL) | No heavy ORM; catches bad queries at build | SeaORM, Diesel |
| Migrations | **sqlx migrate** | In-tree, one dependency | refinery |
| **Tenant isolation** | **Postgres Row-Level Security** + per-request `tenant_id` via `SET LOCAL`, plus Axum tenant-context middleware | Defense-in-depth: a query bug still can't cross tenants | app-only scoping (weaker) |
| **Authorization (the wedge)** | **Zanzibar-style ReBAC**, embedded in-process, data in our Postgres | Models nested org→space→project→page + groups + guest grants; stays single-binary | see decision #1 |
| AuthN — passwords | **argon2** (`password-hash`) | Modern hashing | — |
| AuthN — sessions | **tower-sessions** (Postgres store) | No extra service; CSRF-friendly | JWT (`jsonwebtoken`) |
| AuthN — passkeys | **webauthn-rs** | Phishing-resistant; serves the security mandate | TOTP (`totp-rs`) |
| AuthN — SSO (v1.x) | **openidconnect** | OIDC for NGOs that federate later | — |
| File/object storage | **object_store** | One API over local FS / S3 / GCS — *exactly* the hybrid story (local self-host, S3 managed) | `aws-sdk-s3` |
| Full-text search | **tantivy** | Embedded, Lucene-class, pure Rust — no Elasticsearch | Postgres FTS (simpler) |
| Background jobs | **apalis** or **sqlxmq** (Postgres-backed) | Avoids a Redis dependency for self-host | Redis + `apalis` |
| Email (invites/notify) | **lettre** | Async SMTP; SES via SMTP creds | — |
| Realtime (presence/live) | **Axum WebSockets** | Presence + live updates in v1 | — |
| Collab docs/whiteboard (post-v1) | **yrs** (Y-CRDT) | Yjs-compatible CRDT when we add co-editing/canvas | — |
| API + extensibility | **REST + OpenAPI via utoipa** | Ranked *Must*; spec → client codegen, webhooks via jobs | `async-graphql` |
| Observability | **tracing** / `tracing-subscriber` | Structured logs/spans | — |
| Hardening | `tower_governor` (rate limit), `validator`, `secrecy`, secure headers, CSRF | Standard Tower/Axum middleware | — |
| Config | **figment** + env | Secrets via env / `secrecy` | `config` |
| Frontend | **Leptos (SSR) + Axum** | Full-Rust, fast, shared types; Leptos hit 1.0 late 2025 | see decision #2 |
| Rich-text/editor | ProseMirror/TipTap doc model (JSON), editor via JS interop | Rust-native editors are immature; store structured JSON | Markdown-only |
| Packaging | Static **musl binary** + Docker; one-command install | Delivers the cheap-self-host wedge | — |

## The two decisions to settle with a short prototype

**Decision 1 — Authorization engine (highest-stakes; it's the product).**
Model it Zanzibar-style (relationships → roles → resources, with inheritance for
nested spaces/pages and group + guest grants). Options:
- **Embedded, in our DB** — evaluate **`pemba`** (embedded Zanzibar-style ReBAC,
  data in Postgres, differential-tested against SpiceDB) or a bespoke minimal
  engine on Postgres. ✅ keeps single-binary self-host; ⚠️ young/our-maintained.
- **`casbin-rs`** (Apache, mature, in-process) — solid RBAC/ABAC but weaker at
  graph/relationship checks, so worse for nested inheritance.
- **SpiceDB sidecar** (via `beep-authz`/official Rust SDK) — most battle-tested,
  but adds a service → breaks "light self-host." Good candidate for the *managed*
  tier only.
- **Recommendation:** design one `Authorizer` trait; ship an **embedded ReBAC**
  implementation for self-host; keep the seam so the managed tier can swap in
  SpiceDB at scale. Prototype the model + core checks first, with differential
  tests against SpiceDB for correctness.

**Decision 2 — Frontend: full-Rust (Leptos) vs TS SPA.**
- **Leptos + Axum** — one language, fast SSR, shared types; matches the "Rust
  app" mandate. ⚠️ smaller ecosystem/hiring pool, API churn history, and rich
  interactions (drag-drop boards, editor) cost more than React.
- **TS SPA (React/Svelte/Solid)** on the Axum API — mature UI ecosystem, bigger
  hiring pool; ⚠️ two languages, no shared types (mitigate with OpenAPI codegen).
- **Recommendation:** **Leptos** for the app shell/most views (honours the
  mandate and dogfood cohesion), with pragmatic **JS interop** for the few
  mature components we won't rebuild (rich-text editor now, whiteboard later).
  Confirm against actual team Rust/TS skill before committing.

## Honest risks

- **Our own authz is the crown jewels *and* the riskiest surface** — must be
  hardened and differential-tested (as `pemba` does vs SpiceDB).
- **Rust fullstack frontend is less mature than TS** → UI velocity risk; mitigate
  with JS interop for rich components and a tight v1 screen count.
- **Greenfield is slower to first-usable** → scope v1 hard: permission wedge +
  boards/tasks + simple docs, nothing more (per brief §3).

## Next steps

1. **Spike (time-boxed):** prototype Decision 1 (embedded ReBAC model + checks,
   differential-tested) and build **one real screen** — a board scoped by
   permissions — to settle Decision 2.
2. Lock the v1 data model around tenants → orgs → spaces → projects/pages, with
   the relationship tuples that drive authorization.
3. Stand up the skeleton: Axum + SQLx + RLS + tenant middleware + auth, as the
   foundation everything else builds on.
