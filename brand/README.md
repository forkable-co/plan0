# Brand & design assets

Forkable logo pack **v1 (November 2026)** — in place and consumed by the site.

```
brand/
  logo/            Full logo set (SVG + PNG), 35 files + PACK-NOTES.txt
  colors.md        Palette with hex values and usage
  type.md          Typeface (Figtree) and roles
  tokens.css       CSS custom properties (--fk-*) for pages to import
  forkable-logo-pack.zip   Original delivery (kept as source)
```

## The mark

A fork: two tines — **orange** (`#f26b1d`, the company) and **blue** (`#1f6fd6`,
the commons) — branching from one **navy** (`#14213d`) stem and node. It reads as a
git-style fork and as the company/commons split at once.

## Logo files (in `logo/`)

| Family | When to use |
| --- | --- |
| `forkable-horizontal-*` | **Primary** logo. Default. |
| `forkable-stacked-*` | Square or tall spaces. |
| `forkable-mark-*` | The fork alone, when the name is nearby. |
| `forkable-wordmark-*` | Name only (outlined, no font needed). |
| `forkable-app-icon-*` | Square icon: 1024/512 app stores, 180 Apple touch, 32/16 favicon. |

Variants per family: **colour** (light bg), **reversed** (dark/navy bg),
**mono-navy** and **mono-white** (one-colour print, embroidery, stamps). All have
transparent backgrounds and built-in clear space.

## Palette & type

- Navy `#14213d` · Orange `#f26b1d` (company) · Blue `#1f6fd6` (commons) — see
  [`colors.md`](./colors.md).
- Figtree ExtraBold (800) for the wordmark; Figtree for live text — see
  [`type.md`](./type.md).

## Used by the site

`site/index.html` imports Figtree, uses the `--fk-*` palette inline, renders the
fork mark inline (navy parts mapped to `currentColor` so it works in both themes),
and sets its favicon/touch-icon from `site/assets/forkable-app-icon.svg`. Source
icons are copied into `site/assets/`.

> **Trademark:** the "Forkable" name and marks are intended to be held by the
> **Forkable Foundation** and governed by a trademark policy applied equally to all
> members.
