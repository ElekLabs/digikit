// Test locations (docs/TESTING.md "Test names and locations"): a test project under `runtime/core/tests/`, `services/<x>/tests/` or
// `runtime/platform/<x>/tests/` whose `implicitDependencies` name a service or platform module (`core/services/<y>`, `runtime/platform/<y>`)
// other than the one the tree belongs to, and not the tree's own project (`runtime/core` for the core tree), fails: such a test's change
// trigger is another owner's code, so it belongs in that owner's tests/. No baseline. Only tracked files are read (`git ls-files`).
// The file-name rules are ast-grep rules (tools/lint/arch/rules/test-name-*.yml).
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');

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

/** The test project dirs among the tracked `files` that name only foreign owners; `readJson` reads a project.json. */
export function scan(files, readJson) {
  const projects = files.filter((f) => basename(f) === 'project.json').map((f) => [dirname(f), readJson(f)]);
  const dirs = new Map(projects.flatMap(([dir, j]) => (j?.name ? [[j.name, dir]] : []))); // project name to its dir
  return projects.filter(([dir, j]) => j && foreignOwners(dir, j, dirs).length > 0).map(([dir]) => dir);
}

function main() {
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
  const found = scan(files, readJson).toSorted();
  console.log(`test-names: owner ${found.length}`);
  if (found.length > 0) {
    for (const dir of found) console.error(`  owner: ${dir}`);
    console.error('test-names: violations. See docs/TESTING.md "Test names and locations".');
    process.exit(1);
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) main();
