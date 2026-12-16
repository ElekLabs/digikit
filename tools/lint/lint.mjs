// `pnpm lint`'s oxlint run and the ratchet of its warnings (docs/TESTING.md "Type-aware lint"). oxlint runs once, with JSON output:
//
//   - an error fails the run and is printed as `file:line:col: rule: message`;
//   - a warning is not printed. The warnings still in the code are counted per file and rule in config/lint-warnings-baseline.json
//     (`file: rule` -> count) and the count only goes down: tools/lint/ratchet.mjs compares the baseline with its version at the merge-base,
//     so neither `--write` nor an edit raises one. A file with more warnings of a rule than the baseline allows fails and names the lines;
//     a count that fell asks for the baseline to shrink (`node tools/lint/lint.mjs --write`).
//
// Editors read the same `.oxlintrc.json` and show every warning; only this run is quiet about the ones the baseline holds.
import { spawnSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { growth, shrunk } from './ratchet.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const REL = 'config/lint-warnings-baseline.json';
const COMMENT =
  'Ratchet: oxlint warnings still in the code, counted per `file: rule` (tools/lint/lint.mjs, docs/TESTING.md "Type-aware lint"). It only shrinks: a count falls when its warnings are fixed, none rises and no entry joins; `node tools/lint/lint.mjs --write` regenerates it.';

/** The baseline as one entry per warning (`file: rule #n`), the form the shared ratchet compares. */
const pick = (json) =>
  Object.entries(json.warnings).flatMap(([key, n]) => Array.from({ length: n }, (_, i) => `${key} #${i + 1}`));

/** The counts of a list of entries `key #n`. */
const counts = (entries) => {
  const out = {};
  for (const e of entries) {
    const key = e.slice(0, e.lastIndexOf(' #'));
    out[key] = (out[key] ?? 0) + 1;
  }
  return out;
};

const runOxlint = () => {
  const run = spawnSync(join(root, 'node_modules/.bin/oxlint'), ['--type-aware', '-f', 'json'], {
    cwd: root,
    encoding: 'utf8',
    maxBuffer: 256 * 1024 * 1024,
  });
  try {
    return JSON.parse(run.stdout).diagnostics;
  } catch {
    process.stderr.write(`oxlint failed (${run.status}): ${run.stderr.slice(0, 2000)}${run.stdout.slice(0, 2000)}\n`);
    process.exit(1);
  }
};

const rule = (d) => d.code.replace(/\(/, '/').replace(/\)$/, '');
const at = (d) => d.labels?.[0]?.span ?? { line: 0, column: 0 };

const diagnostics = runOxlint();
const errors = diagnostics.filter((d) => d.severity === 'error');
const warnings = diagnostics.filter((d) => d.severity === 'warning');

const lines = new Map(); // `file: rule` -> the lines of its warnings
for (const d of warnings) {
  const key = `${d.filename}: ${rule(d)}`;
  lines.set(
    key,
    [...(lines.get(key) ?? []), at(d).line].toSorted((a, b) => a - b),
  );
}
const found = [...lines].flatMap(([key, ls]) => ls.map((_, i) => `${key} #${i + 1}`)).toSorted();

if (process.argv.includes('--write')) {
  if (errors.length > 0) {
    process.stderr.write(`${errors.length} oxlint errors: fix them first (pnpm lint)\n`);
    process.exit(1);
  }
  const { keep, refused } = shrunk(root, REL, pick, found);
  if (refused.length > 0) {
    process.stderr.write(
      `not at the merge-base, so not recorded (fix the warning):\n${refused.map((x) => `  ${x}`).join('\n')}\n`,
    );
    process.exit(1);
  }
  const sorted = Object.fromEntries(Object.entries(counts(keep)).toSorted(([a], [b]) => a.localeCompare(b)));
  writeFileSync(join(root, REL), `${JSON.stringify({ _comment: COMMENT, warnings: sorted }, null, 1)}\n`);
  process.exit(0);
}

const problems = [];
for (const d of errors) problems.push(`${d.filename}:${at(d).line}:${at(d).column}: ${rule(d)}: ${d.message}`);

if (problems.length === 0) {
  const baseline = JSON.parse(readFileSync(join(root, REL), 'utf8')).warnings;
  for (const x of growth(root, REL, pick))
    problems.push(`${x}: in the lint-warnings baseline but not at the merge-base; the baseline only shrinks`);
  for (const [key, ls] of lines) {
    const allowed = baseline[key] ?? 0;
    if (ls.length > allowed)
      problems.push(
        `${key}: ${ls.length} warnings, the baseline allows ${allowed} (lines ${ls.join(', ')}): fix the new one (docs/TESTING.md "Type-aware lint")`,
      );
  }
  for (const [key, allowed] of Object.entries(baseline)) {
    const now = lines.get(key)?.length ?? 0;
    if (now < allowed)
      problems.push(
        `${key}: ${now} warnings, the baseline holds ${allowed}: fixed, so shrink it (node tools/lint/lint.mjs --write)`,
      );
  }
}

if (problems.length > 0) {
  process.stderr.write(`${problems.join('\n')}\n`);
  process.exit(1);
}
