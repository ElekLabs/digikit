// What counts as a unit-test source: it holds tests, not the product, so an edit of it selects no device or conformance test.
// The rule is data, config/test-source-patterns.json, and this file is its one TS reader: it derives the Nx globs and the name
// test, and it owns the cfg(test) guard. The other readers are tools/nx/emud-key.mjs and
// packages/patchkit-build/src/build/test_source.rs. The `production` input of nx.json is static JSON and is checked against `testSourceGlobs`
// by tools/nx/check-keys.mjs (the `device-keys` target).
import { execFileSync } from 'node:child_process';
import { readFileSync, readdirSync } from 'node:fs';
import { basename, dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { growth } from '../lint/ratchet.mjs';

export const TEST_SOURCES = JSON.parse(
  readFileSync(fileURLToPath(new URL('../../config/test-source-patterns.json', import.meta.url)), 'utf8'),
);

// A name pattern with at most one `*`.
const nameMatches = (pattern, name) => {
  const [head, tail] = pattern.split('*');
  return tail === undefined
    ? name === head
    : name.length >= head.length + tail.length && name.startsWith(head) && name.endsWith(tail);
};

// `rel`: a path inside a project, with `/`.
export const isTestSource = (rel) => {
  const name = basename(rel);
  return (
    dirname(rel)
      .split('/')
      .some((d) => TEST_SOURCES.dirs.includes(d)) ||
    (name.endsWith('.rs') && TEST_SOURCES.rust_files.some((p) => nameMatches(p, name)))
  );
};

// Fixed here, not in the JSON above (every Rust build and the daemon key hash that file): the folders of the rig and the harness, and the test file names.
const TEST_CODE_ROOTS = ['packages/test-support/', 'packages/sharc-rig-kit/'];
const TEST_CODE_FILES = ['*.test.ts', '*.test.mjs'];
/** A file named like a test (`*.test.ts`, `*.test.mjs`), by path. */
export const isTestFileName = (path) => TEST_CODE_FILES.some((pattern) => nameMatches(pattern, basename(path)));
/** Test code, by path (repository-relative): a unit-test source, a file of the harness (`TEST_CODE_ROOTS`) or a file named like a test.
 * The one definition the gate reads: a change to test code selects its own unit and contract tests and the device test files that changed, never the basic device check. */
export const isTestCode = (path) =>
  isTestSource(path) || TEST_CODE_ROOTS.some((root) => path.startsWith(root)) || isTestFileName(path);

/** The exclusion globs of the rule below `base` (for example `!{projectRoot}`): one per test directory, one for the file names.
 * `ext` narrows the directory globs to a file extension (`.rs`); the name glob is Rust only. */
export const testSourceGlobs = (base, ext = '') => [
  ...TEST_SOURCES.dirs.map((d) => `!${base}/**/${d}/**/*${ext}`),
  `!${base}/**/{${TEST_SOURCES.rust_files.join(',')}}`,
];

// The line that declares `mod <name>;` and the attribute lines right above it (comments are not attributes).
const declarations = (text, name) => {
  const lines = text.split('\n').map((l) => l.trim());
  const decl = new RegExp(`^(?:pub(?:\\([a-z]+\\))? )?mod ${name};`);
  return lines.flatMap((line, i) => {
    if (!decl.test(line)) return [];
    const attrs = [];
    for (let j = i - 1; j >= 0 && (lines[j].startsWith('#[') || lines[j].startsWith('//')); j--)
      if (lines[j].startsWith('#[')) attrs.push(lines[j]);
    return [attrs];
  });
};
const CFG_TEST = /^#!?\[cfg\((?:all\()?test\b/;

/** The Rust test sources of the workspace (relative names) that a release build could compile in: a name that matches the rule
 * and is neither declared as `mod x;` behind `#[cfg(test)]` (or `cfg(all(test, ...))`) in a sibling or parent file, nor a
 * file with an inner `#![cfg(test)]`. `files` are the Rust files to check (relative, `/`-separated); files below a test directory
 * are integration tests and no modules. */
export const unguardedTestSources = (workspaceRoot, files) => {
  const inTestDir = (rel) =>
    rel
      .split('/')
      .slice(0, -1)
      .some((d) => TEST_SOURCES.dirs.includes(d));
  const guarded = (rel) => {
    const text = readFileSync(join(workspaceRoot, rel), 'utf8');
    if (text.split('\n').some((l) => l.trim().startsWith('#![') && CFG_TEST.test(l.trim()))) return true;
    const own = join(workspaceRoot, dirname(rel));
    const name = basename(rel, '.rs');
    const parents = [own, dirname(own)].flatMap((d) =>
      readdirSync(d)
        .filter((f) => f.endsWith('.rs') && join(d, f) !== join(workspaceRoot, rel))
        .map((f) => join(d, f)),
    );
    const found = parents.flatMap((p) => declarations(readFileSync(p, 'utf8'), name));
    return found.length > 0 && found.every((attrs) => attrs.some((a) => CFG_TEST.test(a)));
  };
  return files.filter((rel) => rel.endsWith('.rs') && !inTestDir(rel) && isTestSource(rel) && !guarded(rel)).toSorted();
};

/** The Rust files git tracks below `workspaceRoot`: the same set the Nx input `**\/*.rs` sees (ignored trees left out). */
export const trackedRustFiles = (workspaceRoot) =>
  execFileSync('git', ['ls-files', '-z', '--', '*.rs'], { cwd: workspaceRoot, encoding: 'utf8' })
    .split('\0')
    .filter(Boolean);

const TEST_ATTRIBUTE = /^\s*#\[\s*(?:[A-Za-z_][\w]*::)*test\s*(?:\(.*\))?\s*\]/;
const FN_NAME = /^\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?(?:unsafe\s+)?fn\s+(\w+)/;

// Test functions of one Rust file: a `test` attribute (`#[test]`, `#[tokio::test(..)]`, any `#[path::test]`) and the next `fn`.
export const rustTestsOf = (text) => {
  const names = [];
  let pending = false;
  for (const line of text.split('\n')) {
    if (/^\s*\/\//.test(line)) continue;
    if (TEST_ATTRIBUTE.test(line)) {
      pending = true;
      continue;
    }
    if (!pending) continue;
    const fn = FN_NAME.exec(line);
    if (fn) {
      names.push(fn[1]);
      pending = false;
    } else if (!/^\s*(#\[|$)/.test(line)) pending = false;
  }
  return names;
};

/** Whether a tracked Rust file below `root` holds a test (the ledger's source scan), so a crate can be cached only when it has tests. */
export const hasRustTests = (workspaceRoot, root) =>
  execFileSync('git', ['ls-files', '-z', '--', `${root}/*.rs`], { cwd: workspaceRoot, encoding: 'utf8' })
    .split('\0')
    .filter(Boolean)
    .some((f) => rustTestsOf(readFileSync(join(workspaceRoot, f), 'utf8')).length > 0);

const INLINE_TEST_MODULE = /^\s*(?:pub(?:\([a-z]+\))?\s+)?mod\s+(?:\w+_)?tests\s*\{/m;

/** The product Rust files that hold an inline test module body (`mod tests { .. }`, `mod x_tests { .. }`): its text is hashed into the
 * object source hash of its crate, so a test edit regenerates objects. Tests live in `<file>/tests.rs` behind `#[cfg(test)] mod tests;`.
 * `config/inline-tests-baseline.json` lists the files not yet moved (it only shrinks). */
export const inlineTestModules = (workspaceRoot, files) =>
  files
    .filter((rel) => !isTestSource(rel) && INLINE_TEST_MODULE.test(readFileSync(join(workspaceRoot, rel), 'utf8')))
    .toSorted();

// CLI (the `test-source` target of the workspace project): list the unguarded Rust test sources and fail.
if (process.argv[1] === fileURLToPath(import.meta.url) && process.argv.includes('--check')) {
  const root = fileURLToPath(new URL('../..', import.meta.url));
  const bad = unguardedTestSources(root, trackedRustFiles(root));
  if (bad.length > 0) {
    console.error('test-source: Rust test sources not declared behind #[cfg(test)] (the keys hide them):');
    for (const f of bad) console.error(`  ${f}`);
    process.exit(1);
  }
  console.log('test-source: every Rust test source is behind cfg(test)');

  const baseline = JSON.parse(readFileSync(join(root, 'config/inline-tests-baseline.json'), 'utf8')).files;
  const files = trackedRustFiles(root);
  const inline = inlineTestModules(root, files);
  const grown = growth(root, 'config/inline-tests-baseline.json', (j) => j.files);
  const fresh = inline.filter((f) => !baseline.includes(f));
  const stale = baseline.filter((f) => !inline.includes(f));
  if (fresh.length > 0 || stale.length > 0 || grown.length > 0) {
    for (const f of grown)
      console.error(`  ${f}: joined config/inline-tests-baseline.json since the merge-base; the baseline only shrinks`);
    for (const f of fresh)
      console.error(`  ${f}: inline test module: move it to <file>/tests.rs behind #[cfg(test)] mod tests;`);
    for (const f of stale)
      console.error(`  ${f}: no inline test module any more: remove it from config/inline-tests-baseline.json`);
    console.error('test-source: inline test modules in product files (they change the object source hash)');
    process.exit(1);
  }
  console.log(`test-source: no new inline test module (${baseline.length} in the baseline)`);
}
