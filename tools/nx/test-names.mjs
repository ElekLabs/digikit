// Test names and locations (docs/TESTING.md "Test names and locations"). Three rules, each counted against
// tools/nx/test-names.baseline.json; the check fails on ANY difference (a rise, a new entry, or a fall that the author did not
// commit as a smaller baseline). `node tools/nx/test-names.mjs --write` rewrites the baseline; `--report` lists the violations.
//
//   suffix     a test file `<behaviour>.<level>.test.<ext>` whose level is outside LEVELS (none, integration, wasm, hostc, rig,
//              device, manual.device, and page: a unit test on a DOM).
//   device-id  a test file name that holds a device id or name word (the registry in devices/*.toml, the same patterns as
//              device-literals.mjs).
//   owner      a test project under `runtime/core/tests/`, `services/<x>/tests/` or `runtime/platform/<x>/tests/` whose
//              `implicitDependencies` name a service or platform module (`core/services/<y>`, `runtime/platform/<y>`) other than
//              the one the tree belongs to, and not the tree's own project (`runtime/core` for the core tree): such a test's
//              change trigger is another owner's code, so it belongs in that owner's tests/.
// Only tracked files are read (`git ls-files`).
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { loadDevices } from '../../packages/devices/src/node.ts';
import { literalPatterns } from './device-literals.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const BASELINE = join(root, 'tools/nx/test-names.baseline.json');

/** The levels a test file name may end in (before `.test.<ext>`); a name with no level suffix is a unit test. */
export const LEVELS = new Set(['integration', 'wasm', 'hostc', 'rig', 'device', 'manual.device', 'page']);
const TEST_FILE = /\.test\.(?:ts|tsx|mjs)$/;

/** The owner a test project dir sits in: `{ tree, own }` (the owner's project name and the name of its own whole project), or undefined. */
export function treeOf(dir) {
  if (dir === 'runtime/core/tests' || dir.startsWith('runtime/core/tests/'))
    return { tree: 'runtime/core', own: 'core/runtime' };
  let m = /^services\/([^/]+)\/tests(?:\/|$)/.exec(dir);
  if (m) return { tree: `core/services/${m[1]}`, own: `core/services/${m[1]}` };
  m = /^runtime\/platform\/([^/]+)\/tests(?:\/|$)/.exec(dir);
  if (m) return { tree: `runtime/platform/${m[1]}`, own: undefined };
  return undefined;
}

/** A dependency's owner: `core/services/<x>` by name, a platform module (a project under runtime/platform/<x>) by its dir. */
const ownerOf = (dep, dirs) => {
  if (/^core\/services\/[^/]+$/.test(dep)) return dep;
  const m = /^runtime\/platform\/([^/]+)(?:\/|$)/.exec(dirs.get(dep) ?? '');
  return m ? `runtime/platform/${m[1]}` : undefined;
};

/** The foreign owners a test project names, or [] when the tree owns it. */
export function foreignOwners(dir, project, dirs) {
  const t = treeOf(dir);
  if (!t) return [];
  const deps = project.implicitDependencies ?? [];
  if (t.own && deps.includes(t.own)) return []; // the owner's whole project: its own test
  const named = [...new Set(deps.map((d) => ownerOf(d, dirs)).filter(Boolean))];
  if (named.length === 0 || named.includes(t.tree)) return [];
  return named;
}

export function suffixOf(file) {
  const stem = basename(file).replace(TEST_FILE, '');
  const parts = stem.split('.');
  if (parts.length < 2) return undefined;
  const two = parts.slice(-2).join('.');
  if (two === 'manual.device') return two;
  return parts.at(-1);
}

/** The violations of the three rules over the tracked `files`; `readJson` reads a project.json. Each rule maps path to a count. */
export function scan(files, readJson, devicePathRe) {
  const dirs = new Map(); // project name to its dir
  for (const f of files)
    if (basename(f) === 'project.json') {
      const n = readJson(f)?.name;
      if (n) dirs.set(n, dirname(f));
    }
  const out = { suffix: {}, 'device-id': {}, owner: {} };
  for (const f of files) {
    if (TEST_FILE.test(f)) {
      const s = suffixOf(f);
      if (s !== undefined && !LEVELS.has(s)) out.suffix[f] = 1;
      if (devicePathRe.test(basename(f))) out['device-id'][f] = 1;
    }
    if (basename(f) === 'project.json') {
      const dir = dirname(f);
      const j = readJson(f);
      if (j && foreignOwners(dir, j, dirs).length > 0) out.owner[dir] = 1;
    }
  }
  return out;
}

export function compare(found, baseline) {
  const diffs = [];
  for (const rule of Object.keys(found)) {
    const was = baseline[rule] ?? {};
    for (const p of Object.keys(found[rule])) if (!(p in was)) diffs.push({ rule, path: p, grew: true });
    for (const p of Object.keys(was)) if (!(p in found[rule])) diffs.push({ rule, path: p, grew: false });
  }
  return diffs;
}

function main() {
  const args = new Set(process.argv.slice(2));
  const files = execFileSync('git', ['ls-files', '-z'], { cwd: root, maxBuffer: 1 << 28 })
    .toString()
    .split('\0')
    .filter(Boolean);
  const readJson = (f) => {
    try {
      return JSON.parse(readFileSync(join(root, f), 'utf8'));
    } catch {
      return undefined;
    }
  };
  const found = scan(files, readJson, literalPatterns(loadDevices()).path);
  const sorted = Object.fromEntries(
    Object.entries(found).map(([r, m]) => [
      r,
      Object.fromEntries(Object.entries(m).sort(([a], [b]) => (a < b ? -1 : 1))),
    ]),
  );
  console.log(
    `test-names: ${Object.entries(found)
      .map(([r, m]) => `${r} ${Object.keys(m).length}`)
      .join(', ')}`,
  );
  if (args.has('--write')) {
    writeFileSync(BASELINE, JSON.stringify(sorted, null, 2) + '\n');
    console.log('test-names: baseline written');
    return;
  }
  if (args.has('--report'))
    for (const [r, m] of Object.entries(sorted)) for (const p of Object.keys(m)) console.log(`  ${r}: ${p}`);
  const diffs = compare(found, JSON.parse(readFileSync(BASELINE, 'utf8')));
  if (diffs.length > 0) {
    console.error('test-names: the violations differ from tools/nx/test-names.baseline.json:');
    for (const d of diffs) console.error(`  ${d.rule}: ${d.path} (${d.grew ? 'new' : 'fixed'})`);
    console.error(
      'See docs/TESTING.md "Test names and locations". A fixed entry: commit the smaller baseline (`node tools/nx/test-names.mjs --write`).',
    );
    process.exit(1);
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) main();
