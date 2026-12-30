// The ratchet of the preview-selector rule (tools/lint/rules/preview-selectors.yml, docs/TESTING.md "Selectors"). The rule finds the strings of a
// preview test that are used as a selector; this file picks the selectors out of them and counts as an offender every class selector
// (`.menu-row`), partial attribute match (`[aria-label$="x"]`) and position (`:nth-child`, `:first-child`, `querySelectorAll(...)[n]`). A string
// that only starts with a dot (`'.dks'`) is not one: only the argument of click, pointerClick and rect and the first argument of
// querySelector, querySelectorAll, closest and matches are read. A selector kept in a constant and passed by name is not seen.
//
// The offenders still in the tests are listed in config/preview-selectors-baseline.json, one entry per offender (`file: kind selector`, `#n` for
// a repeat), and the list only shrinks: it uses the shared ratchet (tools/lint/ratchet.mjs, the same `growth` and `shrunk` as test-contract's
// baseline), which compares it with the version at the merge-base. test-contract.mjs runs ast-grep once for every rule and hands the matches here.
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { growth, shrunk } from './ratchet.mjs';

const REL = 'config/preview-selectors-baseline.json';
const COMMENT =
  'Ratchet: selectors in preview tests that still use a CSS class, a position or a partial attribute match (tools/lint/preview-selectors.mjs, docs/TESTING.md "Selectors"). It only shrinks: an entry leaves when its test is migrated to byRole/byTestId, none joins; `node tools/lint/test-contract.mjs --write` regenerates it.';

const pick = (json) => json.offenders;

// the selector of a call: its first string argument
const CALL = /(querySelector(?:All)?|closest|matches)\(\s*(['"`])((?:(?!\2)[^\\]|\\.)*)\2/g;
const INDEXED = /querySelectorAll\((?:[^()]|\([^()]*\))*\)\s*\]?\s*\[(?!\.\.\.)/g;

/** What is wrong with one selector, as [kind, text] pairs. */
const offences = (selector) => {
  // an interpolation is not selector text, and the value of an attribute may hold anything
  const s = selector.replace(/\$\{[^}]*\}/g, '').replace(/"[^"]*"|'[^']*'/g, '""');
  const out = [];
  for (const m of s.matchAll(/(?:^|[\s>+~,(])(\.[A-Za-z_-][\w-]*)/g)) out.push(['class', m[1]]);
  for (const m of s.matchAll(/\[[\w-]+[\^$*]=/g)) out.push(['partial attribute', m[0]]);
  for (const m of s.matchAll(
    /:(?:nth-child|nth-of-type|nth-last-child|first-child|last-child|first-of-type|last-of-type)\b/g,
  ))
    out.push(['position', m[0]]);
  return out;
};

/** The offences of one matched string (a quoted selector argument, or a script that queries). */
const inString = (text) => {
  const calls = [...text.matchAll(CALL)];
  if (calls.length === 0) return offences(text.slice(1, -1));
  const out = calls.flatMap((m) => offences(m[3]));
  for (const _ of text.matchAll(INDEXED)) out.push(['position', 'querySelectorAll(...)[n]']);
  return out;
};

/** Every offender of the matches, as stable entries: `file: kind selector`, a repeat in the same file numbered `#2`, `#3`. */
export const offenders = (matches) => {
  const seen = new Map();
  const out = [];
  for (const m of matches.filter((x) => x.ruleId === 'preview-selectors')) {
    for (const [kind, text] of inString(m.text)) {
      const key = `${m.file}: ${kind} ${text}`;
      const n = (seen.get(key) ?? 0) + 1;
      seen.set(key, n);
      out.push(n === 1 ? key : `${key} #${n}`);
    }
  }
  return out.toSorted();
};

const baselineList = (root) => pick(JSON.parse(readFileSync(join(root, REL), 'utf8')));

/** The failures of the rule: the offenders against the baseline, and the baseline against the merge-base. */
export const problems = (root, matches) => {
  const found = offenders(matches);
  const baseline = baselineList(root);
  return [
    ...growth(root, REL, pick).map(
      (x) => `${x}: in the selector baseline but not at the merge-base; the baseline only shrinks`,
    ),
    ...found
      .filter((x) => !baseline.includes(x))
      .map((x) => `${x}: use byRole or byTestId (docs/TESTING.md "Selectors")`),
    ...baseline.filter((x) => !found.includes(x)).map((x) => `${x}: fixed; remove it from ${REL} (--write)`),
  ];
};

/** The offenders `--write` refuses: not in the merge-base baseline. */
export const refused = (root, matches) => shrunk(root, REL, pick, offenders(matches)).refused;

/** Write the baseline from the matches. */
export const write = (root, matches) =>
  writeFileSync(
    join(root, REL),
    JSON.stringify({ _comment: COMMENT, offenders: shrunk(root, REL, pick, offenders(matches)).keep }, null, 2) + '\n',
  );
