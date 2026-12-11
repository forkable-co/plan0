// plan0 i18n runtime (craft-i18n catalog format, TypeScript implementation).
// Consumes the per-locale JSON that scripts/i18n-build.mjs compiles from
// web/i18n/<locale>/*.tsv. English is the default: keys ARE the English source
// text, so English needs no catalog and a missing translation shows English.

import localesIndex from "./generated/locales.json";

type Forms = Record<string, string>; // CLDR category -> plural form
type Entry = string | Forms;
type Catalog = Record<string, Entry>; // "context\0source" -> entry

export type LocaleInfo = { locale: string; name: string };
export const LOCALES: LocaleInfo[] = localesIndex as LocaleInfo[];

const SEP = "\u0000";
// Vite code-splits each generated locale into its own chunk, fetched on demand.
const loaders = import.meta.glob("./generated/catalogs/*.json") as Record<
  string,
  () => Promise<{ default: Catalog }>
>;

let active = "en";
let catalog: Catalog = {};

export function activeLocale(): string {
  return active;
}

/** Load a locale's catalog chunk and make it active. Unknown locale → English. */
export async function loadLocale(locale: string): Promise<void> {
  if (locale === "en" || !LOCALES.some((l) => l.locale === locale)) {
    active = "en";
    catalog = {};
    return;
  }
  const loader = loaders[`./generated/catalogs/${locale}.json`];
  if (!loader) {
    active = "en";
    catalog = {};
    return;
  }
  catalog = (await loader()).default;
  active = locale;
}

type Vars = Record<string, string | number>;

function interpolate(s: string, vars?: Vars): string {
  if (!vars) return s;
  return s.replace(/\{(\w+)\}/g, (m, k) => (k in vars ? String(vars[k]) : m));
}

function lookup(context: string, source: string): Entry | undefined {
  return catalog[context + SEP + source];
}

/** Translate a plain string. The English source is the key. */
export function t(source: string, vars?: Vars): string {
  const e = lookup("", source);
  return interpolate(typeof e === "string" ? e : source, vars);
}

/** Translate a string whose meaning is disambiguated by `context`. */
export function tc(context: string, source: string, vars?: Vars): string {
  const e = lookup(context, source) ?? lookup("", source);
  return interpolate(typeof e === "string" ? e : source, vars);
}

/** Translate a count-selected string. `one`/`other` are the English forms. */
export function tn(one: string, other: string, n: number, vars?: Vars): string {
  const v: Vars = { n, ...vars };
  const e = lookup("@plural", `${one}|${other}`);
  if (e && typeof e !== "string") {
    const cat = new Intl.PluralRules(active).select(n);
    const form = e[cat] ?? e.other;
    if (form) return interpolate(form, v);
  }
  const cat = new Intl.PluralRules("en").select(n);
  return interpolate(cat === "one" ? one : other, v);
}
