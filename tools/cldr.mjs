// SPDX-License-Identifier: MIT
// Recompute the locale choices with full ICU (Node 26.14.0). No network.
import { readFileSync } from "node:fs";
import { strict as assert } from "node:assert";
assert.equal(process.versions.cldr, "48.0");
// cargo run -q -p ft-text --example cldr > target/locales.tsv
// node tools/cldr.mjs target/locales.tsv
const order = readFileSync("crates/text/src/order.rs", "utf8");
const rows = readFileSync(process.argv[2], "utf8").trimEnd().split(/\r?\n/);
const categories = ["zero", "one", "two", "few", "many", "other"];
function checkLocale(row) {
  const [code, forms, marks, grouped, first, rest] = row.split("\t");
  // All direct integer cases and two full cycles of remainder rules.
  // Fractional and compact notation forms are outside the player’s set.
  const p = new Intl.PluralRules(code);
  const values = Array.from({length: 201}, (_, i) => p.select(i));
  const used = categories.filter(category => values.includes(category));
  assert.equal(values.map(s => used.indexOf(s)).join(""), forms, code);
  const fmt = new Intl.NumberFormat(code, {numberingSystem: "latn"});
  const parts = fmt.formatToParts(12345.6);
  const mark = type => parts.find(p => p.type === type).value;
  assert.equal(mark("group").replace("\u00a0", "\u202f") + mark("decimal"), marks, code);
  assert.equal(fmt.formatToParts(1000).some(p => p.type === "group") ? 1000 : 10000, Number(grouped), code);
  const w = new Intl.Locale(code).getWeekInfo();
  assert.equal(w.firstDay % 7, Number(first), code);
  assert.deepEqual([...new Set(rest)].map(Number).sort(), w.weekend.map(d => d % 7).sort(), code);
  return code;
}
// Expand the hand-written alphabets and aliases in the same order as alphabet().
const rules = new Map();
for (const [, codes, raw, extra] of order.matchAll(/r\("([^"]+)", ("[^"]*"|LATIN|HANGUL), "([^"]*)"\)/g)) {
  const letters = raw.startsWith('"') ? raw.slice(1,-1) : order.split("const " + raw + ': &str = "')[1].split('"')[0];
  for (const code of codes.split(" ")) rules.set(code, {letters, extra});
}
function shelves(code) {
  const {letters, extra} = rules.get(code) ?? rules.get("en");
  const lower = s => s.toLocaleLowerCase(code);
  const groups = [...letters].map(s => [lower(s)]);
  for (const more of extra.split(";").filter(Boolean)) {
    const [[base, ...same], ...after] = more.split(" ").map(s => s.split("=").map(lower));
    const at = groups.findIndex(g => g[0] === base);
    if (at >= 0) groups[at].push(...same);
    groups.splice(at < 0 ? groups.length : at + 1, 0, ...after);
  }
  const aliases = new Set(groups.flatMap(g => g.slice(1)));
  return groups.filter(g => !aliases.has(g[0]));
}
const custom = {};
let count = 0, checked = 0;
for (const row of rows) {
  const code = checkLocale(row);
  count++;
  const {compare} = new Intl.Collator(code, {sensitivity:"base", numeric:true});
  let prev;
  function check(a,b,expected) {
    checked++;
    if (Math.sign(compare(a,b)) !== expected) (custom[code] ??= []).push(a + (expected ? "<" : "=") + b);
  }
  for (const [name, ...same] of shelves(code)) {
    if (prev) check(prev,name,-1);
    for (const alias of same) check(name,alias,0);
    prev = name;
  }
}
assert.equal(count, 58);
// Local shelf choices, including foreign letters kept at the end.
assert.deepEqual(custom, {
  ru: ["е=є", "и=і"], bg: ["е=є", "и=і"], uk: ["я<ъ"], be: ["е=є", "я<и"],
  eu: ["n<ñ"], mn: ["е<ё"], th: ["ฮ<ฯ", "ไ<ๅ", "ๅ<ๆ"], ar: ["ء<ا"], fa: ["ء<آ"],
});
assert.equal(checked, 1754);
console.log(count, "locales,", checked, "shelf comparisons against CLDR", process.versions.cldr);
