# plan0 roadmap

Living backlog. `[x]` done · **v1** = first usable release · **later** = post-v1.
Priorities anchored on the capability-matrix ranking (access governance first).

## Done
- [x] Rust/Axum + SQLx + Postgres workspace; Docker Postgres; migrations
- [x] Multi-tenancy via Postgres row-level security (non-superuser app role)
- [x] ReBAC authorizer — model + engine + Postgres tuple store (tested)
- [x] Auth: password signup/login/logout/me + sessions
- [x] Spaces, Pages, Grants (grant/revoke/list)
- [x] OpenAPI spec (utoipa) + generated typed TS client
- [x] React/Vite SPA: login, spaces, pages, TipTap editor + react-markdown
- [x] CI (GitHub Actions): clippy, unit + integration tests, web build

## 1. Identity, accounts & sessions
- [x] **v1** Members (add by email) + user directory
- [x] **v1** Email-invite tokens for users who haven't signed up yet
- [x] **v1** Postgres-backed session store
- [ ] **v1** Multi-org users: active-tenant switcher
- [ ] later Passkeys (webauthn-rs); password reset; email verification; SSO/OIDC
- [ ] later Profile & account settings

## 2. Authorization (the wedge)
- [x] **v1** Grants/share UI — grant/revoke viewer/editor/owner
- [x] **v1** Groups/teams (create, members, grant to a team)
- [x] **v1** Scoped guest sharing (grant a person or team on a space/page)
- [x] **v1** Private pages (page-level restriction beyond space inheritance)
- [ ] later Audit log; differential tests vs SpiceDB; authz caching

## 3. Core content (the planning hub)
- [x] **v1** Boards / kanban (dnd-kit)
- [x] **v1** Page delete; space delete
- [ ] **v1** Sub-pages / ordering / archive
- [x] **v1** Comments & discussion on pages
- [x] **v1** Full-text search (Postgres FTS)
- [x] **v1** Attachments/images (object_store; S3 / local / memory, per instance)
- [ ] later Databases/tables + views; relations; templates; version history; whiteboard (Excalidraw); calendar

## 4. The six NGO areas
- [x] **v1** Space templates + privacy presets (Strategy, Marketing, People/HR, Compliance, Finance, Programs) + restricted spaces (org-level private, now enforced)

## 5. Platform, delivery & security
- [x] **v1** CI (GitHub Actions)
- [x] **v1** Security pass: headers, compression, body limit, request timeout, Secure cookies (config)
- [x] **v1** Rate limiting (per-IP via tower_governor; generous global + strict auth/token routes; RATE_LIMIT toggle)
- [x] **v1** Self-host packaging: server + web Dockerfiles, nginx, prod compose
- [~] **v1** Observability: tracing + request tracing + Prometheus /metrics (request count & latency) in place; error-reporting (Sentry) TODO
- [~] **v1** Email (lettre): transport + per-tenant sender branding + test send done; background-job queue TODO
- [x] **v1** Data export (no lock-in) — GET /v1/export: full tenant JSON (spaces, pages, comments, attachment metadata, cards, members, groups, sharing graph)
- [ ] later Managed multi-tenant hosting tier; code-split web bundle; PWA/offline; mobile

## 6. API & integrations
- [x] **v1** API tokens (personal bearer tokens, hashed, optional expiry, Authorization: Bearer on all routes)
- [ ] **v1** Pagination/filtering; webhooks
- [ ] later GitHub/Slack integrations; AI features

## 7. Product & non-code (founder decisions)
- [ ] now Stand up a stopgap for the founders' own planning while this is built
- [ ] **v1** Confirm product licence (MPL?) and the plan0 name
- [ ] later Target-NGO discovery; managed-vs-self-host GTM

## 8. Quality
- [ ] **v1** Playwright e2e suite in CI (pattern proven manually)
- [ ] **v1** Accessibility pass; broaden coverage
- [ ] later Security review before real Personnel/Compliance data

---

### Progress note (overnight, to 2026-12-09)
Merged in this session (PRs #13–#24): roadmap, CI, members, share UI, boards,
security middleware, self-host Docker, page/space delete, comments, Postgres
session store, search, groups/teams. Each is behind clippy `-D warnings`, unit +
integration tests, and a web build; CI green on `main`.

Remaining v1 is mostly items needing a decision or external config (email/SMTP,
attachments storage, rate-limit tuning, e2e-in-CI, space templates, private
pages, API tokens) — picked up with morning approvals.
