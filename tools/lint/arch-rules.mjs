// The architecture rules that a tool checks (docs/design/architecture-rules.md; docs/ENGINEERING.md "What checks each rule"). What clippy says is the
// ratchet of tools/nx/clippy.mjs; this is the rest, in one run:
//
//   - the ast-grep rules of tools/lint/arch/rules (no static mut, no device cfg, no default method in a Facet, ...), and the two oxlint limits of
//     tools/lint/arch/oxlintrc.json (6 arguments, 800 lines of code): each finding is a case `file: rule`;
//   - the cases that are still in the code are counted per file and rule in config/arch-rules-baseline.json (the files are for reporting). The
//     total of each rule only goes down: the baseline is compared with its version at the merge-base, so neither `--write` nor an edit raises one, and
//     a new case cannot hide behind a fixed one of another rule. A new rule records its cases once, when no rule has gone since the merge-base; a renamed rule keeps the total of its old name. Moving or splitting a file keeps its cases' total, so it passes. A rule with more
//     cases than the baseline allows fails; a total that fell asks for the baseline to shrink (`node tools/lint/arch-rules.mjs --write`);
//   - only git-tracked files count (as in CI), so a scratch file cannot fail or pass a check;
//   - every member of the Cargo workspace opts in to `[workspace.lints]` with `[lints] workspace = true`;
//   - no new Python tool outside the analysis folders (new-python.mjs);
//   - each ast-grep rule has an example that fails and one that passes (`ast-grep test`, tools/lint/arch/rule-tests).
//
//   node tools/lint/arch-rules.mjs                 the whole check (what the `arch-rules` Nx target runs)
//   node tools/lint/arch-rules.mjs --write         shrink the baseline to what the code has now (refuses a rule above its merge-base total)
//   node tools/lint/arch-rules.mjs --files F...    the pre-commit form: the rules over the given files, judged against the baseline
import { spawnSync } from 'node:child_process';
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { workspaceMembers } from '../nx/cargo-members.mjs';
import { addedSince, newPythonProblems } from './new-python.mjs';
import { filesAtMergeBase, renamedSince, tally, textAtMergeBase } from './ratchet.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const REL = 'config/arch-rules-baseline.json';
const SGCONFIG = 'tools/lint/arch/sgconfig.yml';
const RULES = 'tools/lint/arch/rules';
const OXLINTRC = 'tools/lint/arch/oxlintrc.json';
const COMMENT =
  'Ratchet: cases of the architecture rules that are still in the code, counted per `file: rule` (tools/lint/arch-rules.mjs, docs/ENGINEERING.md "What checks each rule"). The total of each rule only shrinks: it falls when cases are fixed and none rises (a case may move between files); `node tools/lint/arch-rules.mjs --write` regenerates it.';
// what the oxlint limits do not apply to: tests, and the kits whose job is to pin a device or a rig
const OXLINT_IGNORES = [
  '**/node_modules/**',
  '**/*.test.*',
  '**/*.d.ts',
  '**/tests/**',
  'packages/test-support/**',
  'packages/sharc-rig-kit/**',
  'apps/desktop/ui/preview/**',
];

const run = (cmd, args) =>
  spawnSync(join(root, 'node_modules/.bin', cmd), args, { cwd: root, encoding: 'utf8', maxBuffer: 256 * 1024 * 1024 });

/** The files git tracks (the index, so a staged new file counts): CI sees only these, so a scratch file cannot fail or pass a check. */
const tracked = () => {
  const done = spawnSync('git', ['ls-files', '-z'], { cwd: root, encoding: 'utf8', maxBuffer: 256 * 1024 * 1024 });
  if (done.status !== 0) throw new Error(`git ls-files failed: ${done.stderr.slice(0, 500)}`);
  return new Set(done.stdout.split('\0'));
};
const inTracked = (cases) => {
  const files = tracked();
  return cases.filter((c) => files.has(c.key.slice(0, c.key.lastIndexOf(': '))));
};

/** The cases of the ast-grep rules, `only` limiting the files. Each is `{ key: 'file: rule', line, message, note }` (message and note are the rule's own). */
export const astGrepCases = (only = []) => {
  // `.github` is a hidden folder; only tracked files count anyway
  const done = run('ast-grep', ['scan', '-c', SGCONFIG, '--json=stream', '--no-ignore', 'hidden', ...only]);
  // ast-grep exits 1 when a rule matches; a run that wrote nothing and failed is a broken rule
  if (done.status !== 0 && done.status !== 1)
    throw new Error(`ast-grep failed (${done.status}): ${done.stderr.slice(0, 500)}`);
  return inTracked(
    done.stdout
      .split('\n')
      .filter((l) => l.startsWith('{'))
      .map((l) => JSON.parse(l))
      // an `ast-grep-ignore` of a rule of another config (tools/lint/rules) is no rule of this one: its owner reports it when unused
      .filter((m) => m.ruleId !== 'unused-suppression')
      .map((m) => ({ key: `${m.file}: ${m.ruleId}`, line: m.range.start.line + 1, message: m.message, note: m.note })),
  );
};

/** The cases of the oxlint limits (`eslint/max-params`, `eslint/max-lines`). */
export const oxlintCases = (only = []) => {
  const args = ['-c', OXLINTRC, '-f', 'json', ...OXLINT_IGNORES.flatMap((p) => ['--ignore-pattern', p]), ...only];
  const done = run('oxlint', args);
  // every given file matched an ignore pattern (a test file, a .d.ts): oxlint prints this line before its JSON and checks nothing
  if (only.length > 0 && (done.stdout + done.stderr).includes('No files found to lint')) return [];
  let diagnostics;
  try {
    diagnostics = JSON.parse(done.stdout).diagnostics;
  } catch {
    throw new Error(`oxlint failed (${done.status}): ${done.stderr.slice(0, 500)}${done.stdout.slice(0, 500)}`);
  }
  return inTracked(
    diagnostics.map((d) => ({
      key: `${d.filename}: ${d.code.replace('(', '/').replace(/\)$/, '')}`,
      line: d.labels?.[0]?.span?.line ?? 0,
      message: d.message,
    })),
  );
};

/** The members of the workspace that do not opt in to `[workspace.lints]`. */
export const crateProblems = (workspaceRoot = root) =>
  workspaceMembers(workspaceRoot)
    .filter(
      (m) => !/^\[lints\]\s*\nworkspace\s*=\s*true\b/m.test(readFileSync(join(workspaceRoot, m, 'Cargo.toml'), 'utf8')),
    )
    .map(
      (m) =>
        `${m}/Cargo.toml: add \`[lints]\` with \`workspace = true\`: the lints of the architecture rules are set once in the root manifest`,
    );

/** The rule of a `file: rule` key. */
const ruleOf = (key) => key.slice(key.lastIndexOf(': ') + 2);
const fileOf = (key) => key.slice(0, key.lastIndexOf(': '));

/** Counts per `file: rule` summed per rule: the number the ratchet decides on (a split moves cases between files, not between rules). */
export const ruleTotals = (counts, keep = () => true) => {
  const out = {};
  for (const [key, n] of Object.entries(counts)) if (keep(key)) out[ruleOf(key)] = (out[ruleOf(key)] ?? 0) + n;
  return out;
};

/** The rules whose total in `now` is above the one in `allowed` (a rule `allowed` lacks allows 0). */
const rulesAbove = (now, allowed) => Object.keys(now).filter((r) => now[r] > (allowed[r] ?? 0));
/**
 * How the rules changed since the merge-base, from the rule ids then and now and git's renames (new id -> old id). A renamed rule keeps the old
 * total. A new rule brings its own cases only when no rule has gone, or a rename would pass as a new rule with more cases.
 */
export const ruleChanges = (now, before, renames = new Map()) => {
  const renamed = new Map([...renames].filter(([to, from]) => now.includes(to) && before.includes(from)));
  const kept = new Set([...now, ...renamed.values()]);
  const fresh = now.filter((r) => !before.includes(r) && !renamed.has(r));
  const gone = before.some((r) => !kept.has(r));
  return { renamed, introduced: gone ? [] : fresh, blocked: gone ? fresh : [] };
};

const NO_CHANGES = ruleChanges([], []);

const ruleId = (file) => file.slice(file.lastIndexOf('/') + 1, -'.yml'.length);

const ruleChangesSinceMergeBase = () => {
  const ids = (files) => files.filter((f) => f.endsWith('.yml')).map(ruleId);
  const renames = [...renamedSince(root)]
    .filter(([to, from]) => dirname(to) === RULES && dirname(from) === RULES)
    .map(([to, from]) => [ruleId(to), ruleId(from)]);
  return ruleChanges(ids(readdirSync(join(root, RULES))), ids(filesAtMergeBase(root, RULES)), new Map(renames));
};

/** The rules of `now` above what the merge-base totals `was` and the rule changes allow, each with the total allowed. */
const grownSince = (now, was, { renamed, introduced }) => {
  const before = ruleTotals(was);
  const allowed = { ...before };
  for (const [to, from] of renamed) allowed[to] = before[from] ?? 0;
  return rulesAbove(now, allowed)
    .filter((r) => !introduced.includes(r))
    .map((r) => [r, allowed[r] ?? 0]);
};

const ownPr = (rule, { renamed, blocked }) =>
  renamed.has(rule) || blocked.includes(rule) ? ': rename or delete a rule in its own PR, without new cases' : '';

/**
 * The problems of the whole run, decided per rule: the code may not have more cases of a rule than the baseline allows, the baseline may not hold
 * more than the merge-base one (`was`, undefined when it is new), and a rule whose total fell asks for the baseline to shrink. Which file holds a
 * case does not matter: moving or splitting a file keeps the total.
 */
export const ratchetProblems = (found, allowed, was, changes = NO_CHANGES) => {
  const now = ruleTotals(found);
  const have = ruleTotals(allowed);
  return [
    ...(was === undefined
      ? []
      : grownSince(have, was, changes).map(
          ([r, before]) =>
            `${r}: the baseline holds ${have[r]} cases, the merge-base ${before}; the baseline only shrinks${ownPr(r, changes)}`,
        )),
    ...rulesAbove(now, have).map((r) => `${r}: ${now[r]} cases, the baseline allows ${have[r] ?? 0}`),
    ...Object.keys(have)
      .filter((r) => (now[r] ?? 0) < have[r])
      .map(
        (r) =>
          `${r}: ${now[r] ?? 0} cases, the baseline holds ${have[r]}: fixed, so shrink it (node tools/lint/arch-rules.mjs --write)`,
      ),
  ];
};

/** The rules `--write` may not record: more cases than the merge-base baseline has (`was` undefined: the baseline that introduces the ratchet). */
export const writeRefusals = (found, was, changes = NO_CHANGES) =>
  was === undefined ? [] : grownSince(ruleTotals(found), was, changes).map(([r]) => `${r}${ownPr(r, changes)}`);

/** What to tell about the cases of one rule: `file:line` of each, then the rule's own message and note (once), so a rejected commit says what is wrong and what to do. */
export const explainCases = (cases) => {
  const lines = cases.map((c) => `    ${fileOf(c.key)}:${c.line}`);
  const first = cases.find((c) => c.message);
  if (first?.message) lines.push(`  ${first.message}`);
  if (first?.note) lines.push(`  ${first.note.trim().split('\n').join('\n  ')}`);
  return lines;
};

/** The pre-commit form: per rule, the cases in the given files against what the baseline holds for those same files (a split keeps the sum). Each problem names the new cases and the rule's message. */
export const caseProblems = (cases, allowed, files) => {
  const inFiles = (key) => files.includes(fileOf(key));
  const now = ruleTotals(tally(cases.map((c) => c.key)), inFiles);
  const have = ruleTotals(allowed, inFiles);
  return rulesAbove(now, have).map((r) =>
    [
      `${r}: ${now[r]} cases in these files, the baseline allows ${have[r] ?? 0}:`,
      ...explainCases(cases.filter((c) => ruleOf(c.key) === r)),
    ].join('\n'),
  );
};

/** The whole-run form: for each rule above its baseline, the cases in the files that hold more of it than the baseline allows that file, with the rule's message. */
export const overCases = (cases, allowed) => {
  const now = tally(cases.map((c) => c.key));
  const over = new Set(rulesAbove(ruleTotals(now), ruleTotals(allowed)));
  return [...over]
    .map((r) => explainCases(cases.filter((c) => ruleOf(c.key) === r && now[c.key] > (allowed[c.key] ?? 0))).join('\n'))
    .filter(Boolean);
};

const baseline = () => JSON.parse(readFileSync(join(root, REL), 'utf8')).cases;

const main = (argv) => {
  const dash = argv.indexOf('--files');
  if (dash !== -1) {
    const files = argv.slice(dash + 1).filter((f) => f !== '--');
    // oxlint given no file lints the whole repo: with no TS/JS staged it does not run
    const scripts = files.filter((f) => /\.(m?[jt]sx?)$/.test(f));
    const cases = [...astGrepCases(files), ...(scripts.length > 0 ? oxlintCases(scripts) : [])];
    const problems = caseProblems(cases, baseline(), files);
    for (const p of problems) console.error(`  ${p}`);
    process.exit(problems.length > 0 ? 1 : 0);
  }
  const cases = [...astGrepCases(), ...oxlintCases()];
  const now = tally(cases.map((c) => c.key));
  if (argv.includes('--write')) {
    const text = textAtMergeBase(root, REL);
    const was = text === undefined ? undefined : JSON.parse(text).cases;
    const refused = writeRefusals(now, was, ruleChangesSinceMergeBase());
    if (refused.length > 0) {
      process.stderr.write(
        `more cases than at the merge-base, so not recorded (fix the case):\n${refused.map((x) => `  ${x}`).join('\n')}\n`,
      );
      process.exit(1);
    }
    const counts = Object.fromEntries(Object.entries(now).toSorted(([a], [b]) => a.localeCompare(b)));
    writeFileSync(join(root, REL), `${JSON.stringify({ _comment: COMMENT, cases: counts }, null, 1)}\n`);
    return;
  }
  const text = textAtMergeBase(root, REL);
  const problems = [
    ...crateProblems(),
    ...newPythonProblems(addedSince(root)),
    ...ratchetProblems(
      now,
      baseline(),
      text === undefined ? undefined : JSON.parse(text).cases,
      ruleChangesSinceMergeBase(),
    ),
  ];
  problems.push(...overCases(cases, baseline()));
  const test = run('ast-grep', ['test', '-c', SGCONFIG]);
  if (test.status !== 0)
    problems.push(
      `ast-grep test: an example of a rule does not hold:\n${test.stdout.slice(-1500)}${test.stderr.slice(-500)}`,
    );
  if (problems.length > 0) {
    process.stderr.write(`${problems.join('\n')}\n`);
    process.exit(1);
  }
};

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) main(process.argv.slice(2));
