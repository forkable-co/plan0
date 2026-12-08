# plan0 roadmap

Living backlog. `[x]` done · **v1** = first usable release · **later** = post-v1.
Priorities anchored on the capability-matrix ranking (access governance first).

## Done
- [x] Rust/Axum + SQLx + Postgres workspace; Docker Postgres; migrations
- [x] Multi-tenancy via Postgres row-level security (non-superuser app role)
- [x] ReBAC authorizer — model + engine + Postgres tuple store (tested)
- [x] Auth: password signup/login/logout/me + sessions
- [x] Spaces (create/list), Pages (create/list/update), Grants (grant/revoke/list)
- [x] OpenAPI spec (utoipa) + generated typed TS client
- [x] React/Vite SPA: login, spaces, pages, TipTap editor + react-markdown

## 1. Identity, accounts & sessions
- [ ] **v1** Members & invites (invite by email, accept, assign role)
- [ ] **v1** Resolve users by email (directory) — grant access to people
- [ ] **v1** Postgres-backed session store; secure cookies, CSRF, expiry/rotation
- [ ] **v1** Multi-org users: active-tenant switcher
- [ ] later Passkeys (webauthn-rs); password reset; email verification; SSO/OIDC
- [ ] later Profile & account settings

## 2. Authorization (the wedge)
- [ ] **v1** Grants/share UI — see access, grant/revoke viewer/editor/owner
- [ ] **v1** Groups/teams (create, add members, grant to group#member)
- [ ] **v1** Scoped guest sharing UX
- [ ] **v1** Private pages (page-level restriction)
- [ ] later Audit log; differential tests vs SpiceDB; authz caching

## 3. Core content (the planning hub)
- [ ] **v1** Boards / kanban (dnd-kit) — the original sprint-board ask
- [ ] **v1** Page tree: sub-pages, ordering, move, delete/archive
- [ ] **v1** Comments & discussion on pages
- [ ] **v1** Full-text search (tantivy)
- [ ] **v1** Attachments/images (object_store)
- [ ] later Databases/tables + views; relations; templates; version history; whiteboard (Excalidraw); calendar; links/mentions

## 4. The six NGO areas
- [ ] **v1** Space templates + permission presets for Strategy, Marketing, Product, People/HR (private), Compliance (private), Company HQ

## 5. Platform, delivery & security
- [ ] **v1** CI (GitHub Actions): clippy, unit + integration tests (Postgres), web build
- [ ] **v1** Email (lettre) + background jobs (apalis/sqlxmq)
- [ ] **v1** Security pass: migrate-vs-runtime role split, rate limiting, headers, input validation, secrets
- [ ] **v1** Self-host packaging: static binary + Docker image + one-command install; data export
- [ ] **v1** Observability: tracing/metrics/error reporting
- [ ] later Managed multi-tenant hosting tier; code-split web bundle; PWA/offline; mobile

## 6. API & integrations
- [ ] **v1** Pagination/filtering; API tokens; webhooks
- [ ] later GitHub/Slack integrations; AI features

## 7. Product & non-code
- [ ] now Stand up a stopgap for the founders' own planning while this is built
- [ ] **v1** Confirm product licence (MPL?) and the plan0 name
- [ ] later Target-NGO discovery; managed-vs-self-host GTM

## 8. Quality
- [ ] **v1** Playwright e2e suite in CI
- [ ] **v1** Accessibility pass; broaden coverage
- [ ] later Security review before real Personnel/Compliance data
