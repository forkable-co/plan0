#!/usr/bin/env node
// Developer report (not a hard CI gate): scans web/src for translated strings
// and flags likely un-wrapped user-facing text.
//
//   pnpm i18n:extract            prints a summary + the un-wrapped candidates
//   pnpm i18n:extract --template writes web/i18n/template.tsv (all wrapped sources)
//
// "Wrapped" = a string literal passed to t(), tc(), tn(). The English source is
// the catalog key, so the template is just those sources, ready to translate.

import { readFileSync, writeFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const WEB = join(dirname(fileURLToPath(import.meta.url)), "..");
const SRC = join(WEB, "src");
const WRITE = process.argv.includes("--template");

function walk(dir) {
  const out = [];
  for (const d of readdirSync(dir, { withFileTypes: true })) {
    const p = join(dir, d.name);
    if (d.isDirectory()) {
      if (d.name === "generated") continue;
      out.push(...walk(p));
    } else if (/\.tsx?$/.test(d.name)) out.push(p);
  }
  return out;
}

const STR = `(?:"((?:[^"\\\\]|\\\\.)*)"|'((?:[^'\\\\]|\\\\.)*)')`;
const T_CALL = new RegExp(`\\bt\\(\\s*${STR}`, "g");
const TC_CALL = new RegExp(`\\btc\\(\\s*${STR}\\s*,\\s*${STR}`, "g");
const TN_CALL = new RegExp(`\\btn\\(\\s*${STR}\\s*,\\s*${STR}`, "g");
// Heuristics for likely un-wrapped user text:
const JSX_TEXT = />\s*([A-Z][A-Za-z][^<>{}]*?)\s*</g; // >Capitalised words<
const ATTR = /\b(placeholder|title|aria-label|alt)=\{?"([^"]+)"/g;

const wrapped = new Set();
const plurals = new Set(); // "one|other" pairs from tn() — emitted as @plural rows
const candidates = [];

for (const file of walk(SRC)) {
  const text = readFileSync(file, "utf8");
  for (const re of [T_CALL]) for (const m of text.matchAll(re)) wrapped.add(m[1] ?? m[2]);
  for (const m of text.matchAll(TC_CALL)) wrapped.add(m[3] ?? m[4]);
  // tn(one, other, …) → one @plural row keyed "one|other" (the runtime's key).
  for (const m of text.matchAll(TN_CALL)) plurals.add(`${m[1] ?? m[2]}|${m[3] ?? m[4]}`);

  const rel = file.slice(WEB.length + 1);
  const lineAt = (idx) => text.slice(0, idx).split("\n").length;
  for (const m of text.matchAll(JSX_TEXT)) {
    const s = m[1].trim();
    if (s.length > 1 && !/^\{/.test(s) && /[a-z]/.test(s)) candidates.push(`${rel}:${lineAt(m.index)}  >${s}<`);
  }
  for (const m of text.matchAll(ATTR)) candidates.push(`${rel}:${lineAt(m.index)}  ${m[1]}="${m[2]}"`);
}

const esc = (s) => s.replace(/\\/g, "\\\\").replace(/\t/g, "\\t").replace(/\n/g, "\\n");
if (WRITE) {
  const plain = [...wrapped].sort().map((s) => `\t${esc(s)}\t`);
  const plural = [...plurals].sort().map((s) => `@plural\t${esc(s)}\t`);
  const header = `# plan0 string template — English sources wrapped in t()/tc()/tn().\n# context <TAB> English source <TAB> translation (fill the third column).\n`;
  writeFileSync(join(WEB, "i18n", "template.tsv"), header + plain.join("\n") + "\n" + plural.join("\n") + "\n");
  console.log(`i18n: wrote web/i18n/template.tsv (${wrapped.size} plain + ${plurals.size} plural sources).`);
}

console.log(`\ni18n: ${wrapped.size} wrapped string(s) + ${plurals.size} plural(s).`);
console.log(`i18n: ${candidates.length} likely un-wrapped candidate(s):`);
for (const c of candidates) console.log("  " + c);
process.exit(0);
