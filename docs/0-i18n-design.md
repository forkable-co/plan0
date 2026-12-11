# 0-i18n design — frontend localization for the 0 suite (v0.1)

> **Decision (proposed, needs sign-off):** adopt storytold **craft-i18n's catalog
> format verbatim** (TSV, English-keyed), but ship a **small TypeScript runtime**
> rather than reuse craft's Rust one — because plan0's UI is React, not a Rust/wasm
> app. Keep the runtime **in plan0** for v1; promote it to a shared location only
> when a second TS app needs it (the same discipline that governed the `zero-*`
> crate extractions). Catalogs live **in-repo** at `web/i18n/` for v1; a standalone
> `0-i18n` data repo is the cutover target, not the starting point.

This mirrors the `zero-authz` process: audit the parity target, separate what is
genuinely reusable from what is app-specific, and record the decisions before
writing code. Nothing here is built yet — this doc is the thing to review.

---

## 1. Problem

plan0's interface is English-only, hardcoded. ~200–300 user-facing strings live
inline across `web/src/` (`board.tsx`, `App.tsx`, `editor.tsx`, `roadmap.tsx`,
`slash.tsx`, `toast.tsx`) as JSX text, `placeholder`/`title`/`aria-label`
attributes, and `<option>` labels. There is no i18n library, no catalog, no
extraction, no locale switch.

The mission is cash-starved NGOs **worldwide**. An English-only UI is a hard wall
for a large share of them. i18n is the single most on-mission feature still
un-started, and unlike layering enforcement or the care0 port it touches only one
app's frontend — it is self-contained.

The backlog item tracks **parity with storytold's `craft-i18n`**, so the design
starts from what that project actually is.

## 2. Parity target: what craft-i18n is

craft-i18n is a **data repository** (catalogs + CI), paired with a **Rust runtime**
that lives in `craft-libs` (ADR 0002). Seven+ desktop apps (WordCraft, PdfCraft,
…) share it: ~20k strings across up to 22 locales. Salient properties:

- **Catalogs are TSV, keyed by English source text** (ADR 0001), not Fluent/ICU
  message-ids. One row = `context <TAB> English source <TAB> translation`. The
  English *as written at the call site* (`tl!("Save")`) is the key; there are no
  English catalogs.
- **Contexts** are usually empty. Special ones: `@plural` (count-selected),
  `@id` (key is a command id, not English), `@msg` (longer/templated messages with
  `{name}` placeholders).
- **Placeholders** `{name}` must appear in both source and translation; a trailing
  `…` in one requires it in the other; escapes are only `\n \t \\`.
- **Plurals** use CLDR categories in CLDR order (`one|other` English →
  `|`-separated target forms), via `intl_pluralrules`.
- **Fallback chain**, never errors: `pt-br/<app>` → `pt-br/common` → `pt/<app>` →
  `pt/common` → English source.
- **Optional by construction** (ADR 0002 + integration.md): apps never list the
  repo in `Cargo.toml`. A build with no `CRAFT_I18N_DIR` is English-only but still
  builds offline/in a fork. Catalogs are embedded at build time with `include_str!`.
- **Additive shared catalog** (ADR 0003): migrating an app never rewrites a shared
  row; divergent wording becomes an app-local override.

### The mismatch that drives every decision

craft's **runtime is Rust** and its delivery is **build-time embedding into a
Rust/wasm binary** via a `tl!` macro. plan0's UI is a **React 19 + Vite +
TypeScript** SPA talking to the Rust server over JSON. We cannot drop craft's Rust
runtime into the browser bundle, and a `tl!` proc-macro has no analog in TS. So:

- The **catalog format** is reusable as-is, and valuable: it is proven at 20k
  strings, it is what translator tooling (Weblate) already speaks, and matching it
  keeps the door open to shared catalogs/tooling across the 0 suite later.
- The **runtime** must be re-implemented for TS. This is a real, unavoidable
  divergence from craft-i18n ADR 0002 ("runtime in the libs repo"), because our
  libs repo (`0-libs`) is Rust-only and our consumer is not Rust.

## 3. What we keep vs. what diverges (audit)

| Concern | craft-i18n | 0-i18n v1 | Why |
|---|---|---|---|
| Catalog format | TSV, English-keyed | **same, verbatim** | proven; tooling parity |
| `context` / `@plural` / `@id` / `@msg` | yes | **same** | ditto |
| Placeholder + `…` + escape rules | yes | **same** | ditto |
| Fallback chain | region→base→English | **same** | ditto |
| Plural engine | `intl_pluralrules` (Rust) | **native `Intl.PluralRules`** | browser has CLDR built in; zero deps |
| Runtime language | Rust (craft-libs) | **TypeScript** | consumer is React |
| Call site | `tl!("Save")` macro | **`t("Save")` / `<T>`** | no proc-macro in TS |
| Delivery | build-time `include_str!` | **runtime fetch of active locale** | smaller bundle; add locale w/o rebuild |
| Catalog home | separate repo, build via `CRAFT_I18N_DIR` | **in-repo `web/i18n/` (v1)** → `0-i18n` repo (cutover) | match craft's own pre-cutover pattern |
| Runtime home | shared libs repo | **in plan0 (v1)** → shared when 2nd TS app exists | YAGNI; same as `zero-*` extraction timing |

## 4. The decisions (recommended)

**D1 — Catalog format: adopt craft-i18n's TSV format verbatim.** English-keyed
rows, the same `context`/`@plural`/`@id`/`@msg` semantics, the same placeholder,
trailing-`…`, escape, and fallback rules, the same header and per-locale
`common.tsv` + `<app>.tsv` layout. We write a CI check (TS test) enforcing the
subset we use. *Rationale:* the format is the battle-tested, tooling-compatible
part; reinventing it would forfeit Weblate and future cross-suite sharing for no
gain.

**D2 — Runtime: a small TypeScript runtime, kept in plan0 for v1.** ~150–200 LOC:
parse TSV → lookup map, fallback-chain resolution, `{name}` interpolation,
plural selection via `Intl.PluralRules`, a `t()` function + a React `<T>`/`useT()`
hook, and a locale provider. Do **not** pre-extract a shared `@zero/i18n` npm
package until a second TS app exists — same call we made deferring the `zero-*`
crates until plan0 was a real second consumer. *Rationale:* a shared package with
one consumer is speculative; the extraction is cheap to do later and the catalog
format (D1) is the part that actually needs to be stable across apps.

**D3 — Delivery: compile TSV → per-locale JSON at build; fetch the active locale
at runtime.** English is the default and needs no fetch (keys *are* English). A
Vite build step turns each `web/i18n/<locale>/*.tsv` into a code-split JSON chunk
loaded on demand when the user picks that locale. *Rationale:* a web SPA should not
ship every locale in its initial bundle (craft embeds because a desktop binary has
no network); runtime fetch keeps first paint small and lets a locale be added
without an app rebuild — while the *source* format stays identical to craft's.

**D4 — Scope of v1: the React UI only.** Server-side `AppError` / API messages
stay English in v1; localizing them is deferred and, when done, goes via **stable
error codes** the frontend maps, not by translating server strings. Pluralization
via native `Intl.PluralRules`; the craft `{name}` + `@plural` scheme, **not** full
ICU MessageFormat (no `intl-messageformat` dependency). *Rationale:* the frontend
is where the strings and the locale choice live; mixing in server-message
localization doubles the surface and drags in the API error contract. Keep v1
shippable.

## 5. Catalog format (the concrete subset we implement)

```
# <Language> (<locale>) interface catalog for plan0.
# context <TAB> English source <TAB> translation
one row per string:
	Save	Enregistrer                 # plain
menu	Open	Ouvrir                      # context disambiguates a homograph
@plural	{n} card|{n} cards	{n} carte|{n} cartes
@id	language.name	Français            # names the language in its language picker
@msg	Couldn't open {name}: {e}	Impossible d'ouvrir {name} : {e}
```

- Files: `web/i18n/<locale>/common.tsv` and `web/i18n/<locale>/plan0.tsv`.
- Locale dirs are lowercase BCP-47 (`fr`, `pt-br`, `zh-hans`).
- Empty translation ⇒ omit the row (shows English). Never an error.
- CI (a TS test, `web`'s `vitest`/`tsc` tier) enforces: placeholder parity, `…`
  parity, escape whitelist, `@plural` form-count against CLDR, unique
  (context, source) per catalog, required `@id language.name` row, no override
  equal to its shared row.

## 6. Runtime shape (TypeScript, illustrative)

```ts
// 0-i18n runtime (lives in web/src/i18n/ for v1)
export type Catalog = Map<string /* `${context}\u0000${source}` */, string>;

export function resolve(locale: string, ctx: string, source: string): string { /* fallback chain */ }

export function t(source: string, vars?: Record<string, string | number>): string;
export function tc(context: string, source: string, vars?): string;   // disambiguated
export function tn(one: string, other: string, n: number, vars?): string; // @plural via Intl.PluralRules

// React
export function LocaleProvider({ locale, children }): JSX.Element; // lazy-loads the locale chunk
export function useT(): typeof t;
```

Call-site migration is mechanical: `<h3>Backlog</h3>` → `<h3>{t("Backlog")}</h3>`,
`placeholder="Add a card…"` → `placeholder={t("Add a card…")}`. The key is the
English, so a first pass can be a near-find-and-replace, and the English build
behaves identically before any catalog exists.

## 7. Extraction & workflow

- A small extractor script (regex first; TS-AST if needed) scans `web/src/` for
  `t(...)`, `tc(...)`, `tn(...)` string literals and emits a `template.tsv` of all
  source strings — the missing/stale report, analogous to craft's app-side report.
- A feature PR that adds UI text adds **English only** (i.e. just the `t("...")`
  call); translations land later in catalog PRs and show in English until then. A
  missing translation never blocks a PR or a release.
- Locale picker lists only locales that have a `plan0.tsv` (so we never offer a
  language barely translated).

## 8. Non-goals (v1)

- Server/API message localization (deferred; via error codes later).
- Full ICU MessageFormat (gender, nested selects, number/date skeletons) — if a
  date/number needs formatting, use `Intl.DateTimeFormat`/`Intl.NumberFormat`
  directly at the call site.
- A shared `0-i18n` **repo** or shared npm runtime package — v1 is in-repo.
- Right-to-left layout polish — the runtime will set `dir`, but RTL CSS audit is a
  follow-up.
- Translating the marketing site / README / docs.

## 9. Migration path

1. **v1 (this work):** TS runtime in `web/src/i18n/`, catalogs in `web/i18n/`,
   extractor + CI check, plan0's strings wrapped, a locale picker, one real
   non-English seed locale (proposed: **French**) to prove the pipeline end-to-end.
2. **Second TS consumer appears:** extract the runtime to a shared package
   (`@zero/i18n` or a `0-libs`-adjacent TS home — decide then), unchanged format.
3. **Cutover to a `0-i18n` data repo:** move `web/i18n/` catalogs into a standalone
   `0-i18n` repo (craft-i18n parity: data separate from code), wire an opt-in
   build pointer (the `CRAFT_I18N_DIR` analog), and connect Weblate. The catalog
   format never changes across these steps — that is the whole point of D1.

## 10. Acceptance gate (how we know v1 is done)

- Every user-facing string in `web/src/` goes through `t`/`tc`/`tn`; the extractor
  reports zero un-wrapped literals in the known UI files.
- The English build is byte-for-byte behaviourally identical (keys are English).
- One seeded locale (French) renders the board, backlog, roadmap, editor, slash
  menu, and toasts, including at least one `@plural` and one `{name}` string.
- CI format check is green; a deliberately broken catalog row fails it.
- Switching locale in the picker lazy-loads that locale's chunk; an unknown or
  partial locale falls back cleanly to English with no console error.

---

*Status: proposed. Reviewer sign-off on §4 (D1–D4) unblocks implementation.*
