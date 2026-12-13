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

## Internationalisation

Translation **data** lives in the [`0-i18n`](https://github.com/forkable-co/0-i18n) repo; the runtime
is the shared [`@0/i18n`](https://github.com/forkable-co/0-ui/tree/main/packages/i18n). Call sites use
`t`/`tc`/`tn` from `src/i18n`; English is the key, so a missing translation shows English.

`pnpm build` runs `scripts/i18n-build.mjs`, which embeds the catalogs for plan0's locales from a
`0-i18n` checkout:

- Point **`ZERO_I18N_DIR`** at a checkout (`ZERO_I18N_DIR=../0-i18n pnpm build`), or just place a
  `0-i18n` checkout beside this repo — the script finds a sibling automatically.
- **Unset / no checkout:** English-only build (still builds). The release image embeds the data by
  cloning `0-i18n` at the rev pinned in [`.0-i18n-ref`](./.0-i18n-ref) (see `Dockerfile`); bump that
  rev to pick up new translations.

Add or change strings in `0-i18n` (English key in an app PR; translations land there separately).

## Build / typecheck

`pnpm build` (`i18n-build` + `tsc --noEmit` + `vite build`) · `pnpm typecheck`

> Note: `openapi-typescript` uses the classic TypeScript compiler API, so this
> package pins **`typescript@5`** (not the new native TS 7).
