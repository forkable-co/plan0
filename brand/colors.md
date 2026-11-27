# Colour palette

From the Forkable logo pack (v1, Nov 2026).

| Role | Name | Hex | Use |
| --- | --- | --- | --- |
| Ink | Navy | `#14213d` | Primary text, the mark's stem/node, app-icon ground |
| Company | Orange | `#f26b1d` | The trading company (Forkable Ltd); left fork tine |
| Commons | Blue | `#1f6fd6` | The Foundation / open-source commons; right fork tine |

The two accents are semantic: **orange = company, blue = commons.** The fork mark
encodes the split directly — two tines (orange, blue) branching from one navy stem.

## Derived neutrals (site)

Navy-biased neutrals, defined as tokens in [`tokens.css`](./tokens.css):

| Token | Light | Dark |
| --- | --- | --- |
| `--fk-paper` | `#f5f7fa` | `#0d1322` |
| `--fk-surface` | `#ffffff` | `#141b2d` |
| `--fk-muted` | `#5a6478` | `#9aa4bd` |
| `--fk-line` | `#dde2ec` | `#273044` |

On dark backgrounds use the **reversed** logo variants; the navy stem/node of the
colour mark is swapped for `currentColor` in the site so it stays legible in both
themes.
