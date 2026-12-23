// The architecture rules that a tool checks (docs/design/architecture-rules.md; docs/ENGINEERING.md "What checks each rule"). What clippy says is the
// ratchet of tools/nx/clippy.mjs; this is the rest, in one run:
//
//   - the ast-grep rules of tools/lint/arch/rules (no static mut, no device cfg, no default method in a Facet, ...), and the two oxlint limits of
//     tools/lint/arch/oxlintrc.json (6 arguments, 800 lines of code): each finding is a case `file: rule`;
//   - the cases that are still in the code are counted per file and rule in config/arch-rules-baseline.json. The count only goes down:
//     tools/lint/ratchet.mjs compares the baseline with its version at the merge-base, so neither `--write` nor an edit raises one, and a new case
//     in a file cannot hide behind a fixed one of another file or rule. A file with more cases of a rule than the baseline allows fails and names
//     the lines; a count that fell asks for the baseline to shrink (`node tools/lint/arch-rules.mjs --write`);
//   - only git-tracked files count (as in CI), so a scratch file cannot fail or pass a check;
//   - every member of the Cargo workspace opts in to `[workspace.lints]` with `[lints] workspace = true`;
//   - each ast-grep rule has an example that fails and one that passes (`ast-grep test`, tools/lint/arch/rule-tests).
//
//   node tools/lint/arch-rules.mjs                 the whole check (what the `arch-rules` Nx target runs)
//   node tools/lint/arch-rules.mjs --write         shrink the baseline to what the code has now (refuses a case the merge-base baseline lacks)
//   node tools/lint/arch-rules.mjs --files F...    the pre-commit form: the rules over the given files, judged against the baseline
import { spawnSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { workspaceMembers } from '../nx/cargo-members.mjs';
import { fallen, growth, risen, shrunk, tally } from './ratchet.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const REL = 'config/arch-rules-baseline.json';
const SGCONFIG = 'tools/lint/arch/sgconfig.yml';
const OXLINTRC = 'tools/lint/arch/oxlintrc.json';
const COMMENT =
  'Ratchet: cases of the architecture rules that are still in the code, counted per `file: rule` (tools/lint/arch-rules.mjs, docs/ENGINEERING.md "What checks each rule"). It only shrinks: a count falls when its cases are fixed, none rises and no entry joins; `node tools/lint/arch-rules.mjs --write` regenerates it.';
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

/** The cases of the ast-grep rules, `only` limiting the files. Each is `{ key: 'file: rule', line, message }`. */
export const astGrepCases = (only = []) => {
  const done = run('ast-grep', ['scan', '-c', SGCONFIG, '--json=stream', ...only]);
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
      .map((m) => ({ key: `${m.file}: ${m.ruleId}`, line: m.range.start.line + 1, message: m.message })),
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

/** The baseline as one entry per case (`file: rule #n`), the form the shared ratchet compares. */
const pick = (json) =>
  Object.entries(json.cases).flatMap(([key, n]) => Array.from({ length: n }, (_, i) => `${key} #${i + 1}`));

/** The problems of a set of cases against the baseline counts: a key above its count fails and names its lines. */
export const caseProblems = (cases, allowed) => {
  const lines = new Map();
  for (const c of cases)
    lines.set(
      c.key,
      [...(lines.get(c.key) ?? []), c.line].toSorted((a, b) => a - b),
    );
  const now = tally(cases.map((c) => c.key));
  return risen(now, allowed).map(
    (key) =>
      `${key}: ${now[key]} cases, the baseline allows ${allowed[key] ?? 0} (lines ${lines.get(key).join(', ')}): ${cases.find((c) => c.key === key).message}`,
  );
};

const baseline = () => JSON.parse(readFileSync(join(root, REL), 'utf8')).cases;

const main = (argv) => {
  const dash = argv.indexOf('--files');
  if (dash !== -1) {
    const files = argv.slice(dash + 1).filter((f) => f !== '--');
    // oxlint given no file lints the whole repo: with no TS/JS staged it does not run
    const scripts = files.filter((f) => /\.(m?[jt]sx?)$/.test(f));
    const cases = [...astGrepCases(files), ...(scripts.length > 0 ? oxlintCases(scripts) : [])];
    const problems = caseProblems(cases, baseline());
    for (const p of problems) console.error(`  ${p}`);
    process.exit(problems.length > 0 ? 1 : 0);
  }
  const cases = [...astGrepCases(), ...oxlintCases()];
  const now = tally(cases.map((c) => c.key));
  if (argv.includes('--write')) {
    const found = Object.entries(now).flatMap(([key, n]) => Array.from({ length: n }, (_, i) => `${key} #${i + 1}`));
    const { keep, refused } = shrunk(root, REL, pick, found);
    if (refused.length > 0) {
      process.stderr.write(
        `not at the merge-base, so not recorded (fix the case):\n${refused.map((x) => `  ${x}`).join('\n')}\n`,
      );
      process.exit(1);
    }
    const counts = Object.fromEntries(
      Object.entries(tally(keep.map((e) => e.slice(0, e.lastIndexOf(' #'))))).toSorted(([a], [b]) =>
        a.localeCompare(b),
      ),
    );
    writeFileSync(join(root, REL), `${JSON.stringify({ _comment: COMMENT, cases: counts }, null, 1)}\n`);
    return;
  }
  const allowed = baseline();
  const problems = [
    ...crateProblems(),
    ...growth(root, REL, pick).map(
      (x) => `${x}: in the architecture baseline but not at the merge-base; the baseline only shrinks`,
    ),
    ...caseProblems(cases, allowed),
    ...fallen(now, allowed).map(
      (key) =>
        `${key}: ${now[key] ?? 0} cases, the baseline holds ${allowed[key]}: fixed, so shrink it (node tools/lint/arch-rules.mjs --write)`,
    ),
  ];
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
