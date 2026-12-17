// The test-file convention (docs/TESTING.md "Test files"): the kind of a test is its file suffix, and the checks that tie a suffix to
// what the file may touch. Three rules; `node tools/lint/test-contract.mjs` fails on a violation, `--write` regenerates the ratchet baseline.
//
//   boot-imports  a unit or contract test (`*.test.ts` without `.device`/`.rig`/`.integration`) imports no entry point that can start an
//                 emulator, a daemon or a firmware boot (`@digi/test-support/device`, `@digi/control-client/daemon`, a `device/` directory). ast-grep finds the imports (tools/lint/rules/unit-tests-import-no-boot.yml,
//                 `pnpm exec ast-grep scan`); this script only drops the code under test (`start-emulator.test.ts` may import
//                 `start-emulator`) and compares the rest with the baseline, because ast-grep keeps no baseline.
//   helper-contract  a shared helper (a non-test .ts below tests/regression/runtime, or a file of a harnessGroups `files` list in
//                 config/gate.json) has a sibling `<name>.contract.test.ts` (for a package source, in the package's `tests/`). Not a
//                 syntax rule: it asks whether a file exists, which ast-grep cannot see, so it is this script.
//   seam-contract the pilot seams (SEAMS): the seam header has a `<seam>.contract.test.*` and its implementation files, in the listed
//                 directories, start with the seam name (`canvas.rs`, `canvas_map.c`, `canvas_c/`), so one name finds the whole seam.
//   contract-name a directory or test file with "contract" in its name holds `*.contract.test.*` files only (a path rule, again not syntax).
//
// The first two have a ratchet baseline, config/test-contract-baseline.json: a file leaves it when it is fixed, no file joins it. tools/lint/ratchet.mjs
// compares it with the merge-base version, so neither `--write` nor an edit adds a file; a new offender is fixed, not recorded.
import { execFileSync, spawnSync } from 'node:child_process';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import * as previewSelectors from './preview-selectors.mjs';
import { added, growth, renamedSince, shrunk, textAtMergeBase } from './ratchet.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const BASELINE = join(root, 'config/test-contract-baseline.json');
const COMMENT =
  'Ratchet: files that still break the test-file convention (tools/lint/test-contract.mjs, docs/TESTING.md "Test files"). It only shrinks: a file leaves a list when it is fixed, no file joins one; `node tools/lint/test-contract.mjs --write` regenerates it. bootImports: a unit-named test that imports a boot or daemon helper (rename it `.device.test.ts` or drop the import). helpersWithoutContract: a shared helper with no sibling `<name>.contract.test.ts`.';

const git = (...args) => execFileSync('git', args, { cwd: root, encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 });
/** Tracked and new files (a deleted one is skipped), so a rename shows before it is staged. */
const files = () =>
  git('ls-files', '-co', '--exclude-standard')
    .split('\n')
    .filter((f) => f && existsSync(join(root, f)));

const isTest = (f) => /\.test\.(?:ts|tsx|mjs)$/.test(f);

/** Every ast-grep match of tools/lint/rules, parsed. */
const scan = (only = []) => {
  // ast-grep exits 1 when a rule matches; a run that wrote nothing and failed is a broken rule.
  const run = spawnSync(join(root, 'node_modules/.bin/ast-grep'), ['scan', '--json=stream', ...only], {
    cwd: root,
    encoding: 'utf8',
    maxBuffer: 64 * 1024 * 1024,
  });
  if (run.status !== 0 && run.status !== 1)
    throw new Error(`ast-grep failed (${run.status}): ${run.stderr.slice(0, 500)}`);
  return parseFindings(run.stdout);
};
/** The matches of the boot-import rule, minus the code under test: file -> imports. */
export const parseFindings = (stdout) =>
  stdout
    .split('\n')
    .filter((l) => l.startsWith('{'))
    .map((l) => JSON.parse(l));
export const bootImports = (matches) => found(matches.filter((m) => m.ruleId === 'unit-tests-import-no-boot'));
/** The matches of every other rule: no baseline, each is a failure. */
const otherFindings = (matches) =>
  matches
    .filter((m) => m.ruleId !== 'unit-tests-import-no-boot' && m.ruleId !== 'preview-selectors')
    .map((m) => `${m.file}:${m.range.start.line + 1}: ${m.message} (${m.ruleId})`);
const typeOnly = (statement) => {
  const names =
    /\{([^}]*)\}/
      .exec(statement)?.[1]
      .split(',')
      .map((n) => n.trim())
      .filter(Boolean) ?? [];
  return names.length > 0 && names.every((n) => n.startsWith('type '));
};
const found = (matches) => {
  const byFile = new Map();
  for (const m of matches) {
    if (typeOnly(m.lines)) continue; // `import { type A }` loads nothing
    const imported = basename(m.text).replace(/\.ts$/, '');
    const stem = basename(m.file).replace(/(?:\.contract)?\.test\.ts$/, '');
    if (imported === stem) continue; // the test of the helper itself
    byFile.set(m.file, [...(byFile.get(m.file) ?? []), m.text]);
  }
  return byFile;
};

/** The helpers that need a contract, sorted. */
export const helpers = (all) => {
  const gate = JSON.parse(readFileSync(join(root, 'config/gate.json'), 'utf8'));
  const grouped = gate.harnessGroups.flatMap((g) => g.files).flatMap((p) => expand(p, all));
  const shared = all.filter((f) => /^tests\/regression\/runtime\/.+\.ts$/.test(f) && !isTest(f));
  return [...new Set([...grouped, ...shared])].filter((f) => f.endsWith('.ts') && !isTest(f)).toSorted();
};
const expand = (pattern, all) => {
  if (!pattern.includes('*')) return [pattern];
  const prefix = pattern.slice(0, pattern.indexOf('*'));
  return all.filter((f) => f.startsWith(prefix));
};

/** Where the contract of a helper sits: beside it, and for a package source in the package's tests/. */
export const contractOf = (helper) => {
  const own = helper.replace(/\.ts$/, '.contract.test.ts');
  const pkg = /^(packages\/[^/]+)\/src\/(?:.*\/)?([^/]+)\.ts$/.exec(helper);
  return pkg ? [own, `${pkg[1]}/tests/${pkg[2]}.contract.test.ts`] : [own];
};

/** Test files and directories named "contract" that hold a test that is not a contract test. */
export const contractNames = (all) =>
  all.filter((f) => {
    if (!/\.test\.tsx?$/.test(f)) return false; // the Vitest files; a tool's own test may name the tool
    const named = /contract/.test(f.split('/').slice(0, -1).join('/')) || basename(f).includes('contract');
    return named && !/\.contract\.test\.tsx?$/.test(f);
  });

/**
 * The ast-grep findings that fail, judged as CI does: a boot-import file passes when the baseline lists it, every finding of another
 * rule fails. One owner for the check and for the pre-commit hook (`--files FILE...`).
 */
export const findingProblems = (matches, was) => [
  ...[...bootImports(matches).keys()]
    .filter((f) => !was.bootImports.includes(f))
    .map(
      (f) =>
        `${f}: a unit or contract test imports a boot or daemon helper: name it \`.device.test.ts\` or drop the import`,
    ),
  ...otherFindings(matches),
];

/** The pilot seams (docs/TESTING.md "Seam contracts"): the header, and the directories whose files that name `<seam>` implement it. */
export const SEAMS = {
  canvas: {
    header: 'sdk/include/dk/platform/canvas.h',
    impl: ['runtime/platform/ui/src', 'services/machines/src/native_page', 'packages/dkstories/src'],
  },
};

/** What a seam lacks: its header, its `<seam>.contract.test.*`, and implementation files that mention the seam without starting with it. */
export const seamProblems = (all, seams = SEAMS) =>
  Object.entries(seams).flatMap(([seam, { header, impl }]) => {
    const problems = [];
    if (!all.includes(header))
      problems.push(`${header}: the header of seam ${seam} is gone: update SEAMS in tools/lint/test-contract.mjs`);
    if (!all.some((f) => basename(f).startsWith(`${seam}.contract.test.`)))
      problems.push(
        `${header}: seam ${seam} has no \`${seam}.contract.test.*\` (its cases, or the test that runs them)`,
      );
    for (const f of all) {
      const dir = impl.find((d) => f.startsWith(`${d}/`));
      if (!dir) continue;
      const parts = f.slice(dir.length + 1).split('/');
      const odd = parts.find((p) => p.includes(seam) && !new RegExp(`^${seam}(?:[._]|$)`).test(p));
      if (odd)
        problems.push(`${f}: an implementation file of seam ${seam} starts with \`${seam}\` (\`${odd}\`): rename it`);
    }
    return problems;
  });

const baseline = () => JSON.parse(readFileSync(BASELINE, 'utf8'));

// The `ignores` of the rules test-starts-no-process and rust-test-starts-no-process: the group after `# --- to convert` only shrinks (the ratchet
// of the baselines, against the rule file at the merge-base), and every listed file exists. Not checked: that a listed file still starts a process.
const PROCESS_RULES = [
  'tools/lint/rules/test-starts-no-process.yml',
  'tools/lint/rules/rust-test-starts-no-process.yml',
];
const ignored = (text) => [...text.matchAll(/^  - '([^'*]+)'/gm)].map((m) => m[1]);
const processListProblems = () =>
  PROCESS_RULES.flatMap((rel) => {
    const text = readFileSync(join(root, rel), 'utf8');
    const open = (t) => (t === undefined ? undefined : ignored(t.split('# --- to convert')[1] ?? ''));
    return [
      ...added(open(text), open(textAtMergeBase(root, rel)), renamedSince(root)).map(
        (f) => `${rel}: ${f} joined the "to convert" list since the merge-base; the list only shrinks`,
      ),
      ...ignored(text)
        .filter((f) => !existsSync(join(root, f)))
        .map((f) => `${rel}: ${f} is listed but does not exist: remove it`),
    ];
  });
const ratchet = (label, now, was, hint) => {
  const problems = [];
  for (const f of now.filter((x) => !was.includes(x))) problems.push(`${f}: ${hint}`);
  for (const f of was.filter((x) => !now.includes(x)))
    problems.push(`${f}: no longer breaks ${label}: remove it from config/test-contract-baseline.json (--write)`);
  return problems;
};

/** The pre-commit form: the ast-grep rules over the given files only, judged by findingProblems (no repository-wide ratchet: a baselined file that is deleted or renamed fails only in CI). */
const mainFiles = (only) => {
  const problems = findingProblems(scan(only), baseline());
  for (const p of problems) console.error(`  ${p}`);
  process.exit(problems.length > 0 ? 1 : 0);
};

const main = () => {
  const dash = process.argv.indexOf('--files');
  if (dash !== -1) return mainFiles(process.argv.slice(dash + 1));
  const all = files();
  const matches = scan();
  const boot = [...bootImports(matches).keys()].toSorted();
  const missing = helpers(all).filter((h) => !contractOf(h).some((c) => all.includes(c)));
  const REL = 'config/test-contract-baseline.json';
  const lists = { bootImports: (j) => j.bootImports, helpersWithoutContract: (j) => j.helpersWithoutContract };
  if (process.argv.includes('--write')) {
    // --write only removes: an offender the merge-base baseline does not list is fixed, never recorded.
    const b = shrunk(root, REL, lists.bootImports, boot);
    const h = shrunk(root, REL, lists.helpersWithoutContract, missing);
    const refused = [...b.refused, ...h.refused];
    refused.push(...previewSelectors.refused(root, matches));
    if (refused.length > 0) {
      for (const f of refused) console.error(`  ${f}: a new offender; fix it, the baseline only shrinks`);
      console.error('test-contract: baseline not written');
      process.exit(1);
    }
    writeFileSync(
      BASELINE,
      JSON.stringify({ _comment: COMMENT, bootImports: b.keep, helpersWithoutContract: h.keep }, null, 2) + '\n',
    );
    previewSelectors.write(root, matches);
    console.log(`test-contract: baseline written (${b.keep.length} boot imports, ${h.keep.length} helpers)`);
    return;
  }
  const was = baseline();
  const problems = [
    ...Object.entries(lists).flatMap(([name, pick]) =>
      growth(root, REL, pick).map(
        (f) => `${f}: joined ${name} in the baseline since the merge-base; the baseline only shrinks`,
      ),
    ),
    ...ratchet(
      'boot-imports',
      boot,
      was.bootImports,
      'a unit or contract test imports a boot or daemon helper: name it `.device.test.ts` or drop the import',
    ),
    ...ratchet(
      'helper-contract',
      missing,
      was.helpersWithoutContract,
      'a shared helper needs a sibling `<name>.contract.test.ts`',
    ),
    ...processListProblems(),
    ...previewSelectors.problems(root, matches),
    ...otherFindings(matches),
    ...seamProblems(all),
    ...contractNames(all).map(
      (f) => `${f}: "contract" in the name of a test that is not a \`*.contract.test.ts\`: rename it or its directory`,
    ),
  ];
  if (problems.length > 0) {
    for (const p of problems) console.error(`  ${p}`);
    console.error('test-contract: the test-file convention is broken (docs/TESTING.md "Test files")');
    process.exit(1);
  }
  console.log(
    `test-contract: ok (${was.bootImports.length} boot imports and ${was.helpersWithoutContract.length} helpers without a contract in the baseline)`,
  );
};

if (process.argv[1] === fileURLToPath(import.meta.url)) main();
