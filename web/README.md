# plan0 web

React + Vite SPA for plan0. The API client is **generated** from the backend's
OpenAPI spec (`openapi-typescript` for types + `openapi-fetch` for calls) — no
hand-written client.

## Dev

1. Start the backend with Postgres up: `cargo run -p plan0-server` (serves :8080).
2. `pnpm install`
3. `pnpm dev` — Vite proxies `/v1` and `/api-docs` to :8080 so the session
   cookie stays same-origin.

## Regenerate the client when the API changes

    cargo run -p plan0-server -- --dump-openapi > web/openapi.json
    pnpm gen:api

## Build / typecheck

`pnpm build` (`tsc --noEmit` + `vite build`) · `pnpm typecheck`

> Note: `openapi-typescript` uses the classic TypeScript compiler API, so this
> package pins **`typescript@5`** (not the new native TS 7).
