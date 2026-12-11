#!/usr/bin/env node
// Compile + validate plan0's TSV catalogs (craft-i18n format) into per-locale
// JSON the runtime loads. Run by `pnpm build` and `pnpm dev`; a bad row exits
// non-zero, so CI (`pnpm build`) is the catalog gate. `--check` validates
// without writing.
//
// Catalogs: web/i18n/<locale>/common.tsv and web/i18n/<locale>/plan0.tsv
// Output:   web/src/i18n/generated/<locale>.json  (+ locales.json index)
//
// Format (one string per line, TAB-separated):
//   context <TAB> English source <TAB> translation
// context: "" (plain), a label (homograph), or @plural / @id / @msg.

import { readFileSync, writeFileSync, mkdirSync, readdirSync, existsSync, rmSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const WEB = join(dirname(fileURLToPath(import.meta.url)), "..");
const SRC_DIR = join(WEB, "i18n");
const OUT_DIR = join(WEB, "src", "i18n", "generated");
const CHECK = process.argv.includes("--check");
const SEP = "\u0000"; // composite-key separator: context \0 source
const CLDR_ORDER = ["zero", "one", "two", "few", "many", "other"];
const ESCAPE_RE = /\\(?![nt\\])/; // a backslash not part of \n \t \\

const errors = [];
const fail = (file, line, msg) => errors.push(`${file}:${line}: ${msg}`);

/** Placeholders {name} in a column, as a sorted set-string for comparison. */
function placeholders(s) {
  return [...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();
}
const sameSet = (a, b) => a.length === b.length && a.every((x, i) => x === b[i]);

/** CLDR plural categories a locale uses, in CLDR order. */
function pluralCats(locale) {
  const used = new Intl.PluralRules(locale).resolvedOptions().pluralCategories;
  return CLDR_ORDER.filter((c) => used.includes(c));
}

function parseRow(raw) {
  // returns {context, source, translation} or null for comment/blank
  const line = raw.replace(/\r$/, "").replace(/^﻿/, "");
  if (line === "" || line.startsWith("#")) return null;
  const cols = line.split("\t");
  return { cols };
}

/** Parse + validate one catalog file; returns Map(key -> value) for merging. */
function loadCatalog(file, locale, app) {
  const text = readFileSync(file, "utf8");
  const rows = new Map();
  const seen = new Set();
  let hasLangName = false;
  text.split("\n").forEach((raw, i) => {
    const ln = i + 1;
    const parsed = parseRow(raw);
    if (!parsed) return;
    const { cols } = parsed;
    if (cols.length !== 3) return fail(file, ln, `expected 3 TAB columns, got ${cols.length}`);
    const [context, source, translation] = cols;
    const key = context + SEP + source;
    if (seen.has(key)) return fail(file, ln, `duplicate (context, source): "${context}" / "${source}"`);
    seen.add(key);
    if (translation === "") return fail(file, ln, `empty translation — omit the row to show English`);
    for (const c of [source, translation]) if (ESCAPE_RE.test(c)) return fail(file, ln, `invalid escape (only \\n \\t \\\\)`);

    if (context === "@id") {
      if (source === "language.name") hasLangName = true;
      rows.set(key, translation);
      return;
    }
    if (context === "@plural") {
      const srcForms = source.split("|");
      if (srcForms.length !== 2) return fail(file, ln, `@plural source must be "one|other"`);
      if (!sameSet(placeholders(srcForms[0]), placeholders(srcForms[1])))
        return fail(file, ln, `@plural source forms must share placeholders`);
      const cats = pluralCats(locale);
      const forms = translation.split("|");
      if (forms.length !== cats.length)
        return fail(file, ln, `@plural needs ${cats.length} forms for "${locale}" (${cats.join(", ")}), got ${forms.length}`);
      const want = placeholders(srcForms[1]);
      for (const f of forms) if (!sameSet(placeholders(f), want)) return fail(file, ln, `@plural form "${f}" placeholders must match source`);
      rows.set(key, Object.fromEntries(cats.map((c, k) => [c, forms[k]])));
      return;
    }
    // plain, label, or @msg: placeholder + ellipsis parity
    if (!sameSet(placeholders(source), placeholders(translation)))
      return fail(file, ln, `placeholders must match between source and translation`);
    if (source.endsWith("…") !== translation.endsWith("…")) return fail(file, ln, `trailing "…" must match`);
    rows.set(key, translation);
  });
  return { rows, hasLangName, app };
}

function build() {
  if (!existsSync(SRC_DIR)) {
    if (!CHECK) {
      mkdirSync(join(OUT_DIR, "catalogs"), { recursive: true });
      writeFileSync(join(OUT_DIR, "locales.json"), "[]\n");
    }
    console.log("i18n: no web/i18n/ catalogs — English-only build.");
    return;
  }
  const locales = readdirSync(SRC_DIR, { withFileTypes: true })
    .filter((d) => d.isDirectory() && !d.name.startsWith("."))
    .map((d) => d.name);

  const index = []; // { locale, name }
  const output = {}; // locale -> merged map

  for (const locale of locales) {
    if (!/^[a-z]{2,3}(-[a-z0-9]+)*$/.test(locale)) fail(locale, 0, `locale dir must be lowercase BCP-47`);
    const dir = join(SRC_DIR, locale);
    const common = existsSync(join(dir, "common.tsv")) ? loadCatalog(join(dir, "common.tsv"), locale, "common") : null;
    const app = existsSync(join(dir, "plan0.tsv")) ? loadCatalog(join(dir, "plan0.tsv"), locale, "plan0") : null;
    // merge: common first, app overrides.
    const merged = new Map(common?.rows ?? []);
    if (app) {
      for (const [k, v] of app.rows) {
        if (common?.rows.has(k) && JSON.stringify(common.rows.get(k)) === JSON.stringify(v))
          fail(join(dir, "plan0.tsv"), 0, `override equals common row (changes nothing): ${k.replace(SEP, " / ")}`);
        merged.set(k, v);
      }
    }
    // offer a locale only if it has plan0's own catalog (craft parity)
    if (!app) {
      console.log(`i18n: ${locale} has no plan0.tsv — not offered.`);
      continue;
    }
    if (!(common?.hasLangName || app?.hasLangName)) fail(locale, 0, `missing @id language.name row`);
    const name = merged.get("@id" + SEP + "language.name") || locale;
    index.push({ locale, name });
    output[locale] = Object.fromEntries(merged);
  }

  if (errors.length) {
    console.error(`\ni18n: ${errors.length} catalog error(s):`);
    for (const e of errors) console.error("  " + e);
    process.exit(1);
  }
  if (CHECK) {
    console.log(`i18n: ${index.length} locale(s) valid.`);
    return;
  }
  rmSync(OUT_DIR, { recursive: true, force: true });
  mkdirSync(join(OUT_DIR, "catalogs"), { recursive: true });
  // Catalogs live in a subdir so the runtime's import.meta.glob matches only
  // them, never the statically-imported locales.json index.
  for (const { locale } of index) writeFileSync(join(OUT_DIR, "catalogs", `${locale}.json`), JSON.stringify(output[locale]) + "\n");
  writeFileSync(join(OUT_DIR, "locales.json"), JSON.stringify(index, null, 2) + "\n");
  console.log(`i18n: wrote ${index.length} locale(s): ${index.map((i) => i.locale).join(", ") || "(none)"}`);
}

build();
