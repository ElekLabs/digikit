// Which affected quick test tasks `mise run test:changed` runs here, decided per changed file. The rest is left to CI, which runs them all
// for every PR (docs/TESTING.md "Which quick tests run here").
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { readExplain } from './explain.mjs';
import { changedFiles, invocations, loadProjects } from './test-subset.mjs';

export const QUICK_TESTS = ['test-host', 'test-host-c', 'python-tests', 'rust-tests'];
export const BY_FOLDER = 'gate: by folder:';

// Whether a declared input names a concrete folder or file: no wildcard or brace set at the root, and not a whole top-level area (`x/**`).
export const concretePattern = (pattern) => {
  const parts = pattern.replace('{workspaceRoot}/', '').split('/');
  const wild = parts.findIndex((part) => /[*?{[(]/.test(part));
  return wild < 0 || wild > 1 || (wild === 1 && !parts.includes('**'));
};

// The patterns a task declares itself, named inputs expanded, as `--explain` spells them. `^` and other projects' inputs are not its own.
export const ownPatterns = (inputs, named, root) =>
  inputs.flatMap((input) => {
    if (typeof input !== 'string' || /^[!^]/.test(input)) return [];
    if (!input.startsWith('{')) return ownPatterns(named[input] ?? [], named, root);
    return [input.replace('{workspaceRoot}/', '').replace('{projectRoot}', root)];
  });

// The files this choice reads: both ends of a rename, since the folder a file left needs its tests too.
export const folderFiles = (root, base, head, git) => changedFiles(root, base, { head, git, renames: false }).files;

// What py_select reacts to: Python, and the non-Python files of its "sharc-core" suite.
const PY_SELECT_READS = /\.py$|^tools\/sharc_dev\/sharc_(core|transpile)\//;

// `affected`: task id -> reasons of `nx affected --explain`; `files`: the changed files. `untested`: those with no test of their own.
export const localTests = ({ affected, files, projects, named }) => {
  const byName = new Map(projects.map((p) => [p.name, p]));
  const folders = projects.filter((p) => p.root !== '.').toSorted((a, b) => b.root.length - a.root.length);
  const tasks = Object.entries(affected).flatMap(([id, reasons]) => {
    const [project, target] = [id.slice(0, id.indexOf(':')), id.slice(id.indexOf(':') + 1)];
    const { root, tags, config, namedInputs } = byName.get(project);
    // Of the Rust crates the level `test` runs only the cached ones.
    if (target === 'rust-tests' && !tags.includes('rust-cached')) return [];
    const inputs = tags.includes('contract-suite') ? (config[target]?.inputs ?? []) : [];
    const suite = new Set(ownPatterns(inputs, { ...named, ...namedInputs }, root).filter(concretePattern));
    return [{ pair: { project, target }, id, project, suite, reasons }];
  });
  const local = new Set();
  const untested = [];
  for (const file of files) {
    const owner = folders.find((p) => file.startsWith(`${p.root}/`))?.name;
    const only = (id) => tasks.filter((t) => t.id === id);
    const test = /\.test\.(tsx?|mjs)$/.test(file);
    const doc = !test && (file.endsWith('.md') || file.startsWith('docs/'));
    let picked = [];
    if (file.endsWith('.contract.test.ts')) picked = only('workspace:test-host');
    else if (!doc) picked = tasks.filter((t) => t.project === owner && t.id !== 'tools:python-tests');
    if (!doc && !test)
      picked.push(...tasks.filter((t) => t.reasons.some((r) => r.file === file && t.suite.has(r.pattern))));
    // py_select picks the Python test files from the diff itself.
    if (!doc && PY_SELECT_READS.test(file)) picked.push(...only('tools:python-tests'));
    if (!picked.length && !doc && !test) untested.push(file);
    for (const t of picked) local.add(t.pair);
  }
  const pairs = tasks.map((t) => t.pair).filter((p) => local.has(p));
  return { local: pairs, left: tasks.length - pairs.length, untested };
};

// The pass line's note on the changed files that no test here is about, by folder (two levels), the five largest.
export const untestedNote = (files) => {
  const folder = (file) => (dirname(file) === '.' ? file : dirname(file).split('/').slice(0, 2).join('/'));
  const list = Object.entries(Object.groupBy(files, folder)).toSorted((a, b) => b[1].length - a[1].length);
  const shown = list.slice(0, 5).map(([dir, of]) => `${dir} (${of.length})`);
  const more = list.length > 5 ? `, and ${list.length - 5} more` : '';
  return `${files.length} changed files have no test of their own: ${shown.join(', ')}${more}`;
};

// The gate's commands with the quick tests narrowed: the static checks stay `affected`, the local tests become `run-many` calls.
export const byFolder = (specs, diff, root = process.cwd()) => {
  const dir = mkdtempSync(join(tmpdir(), 'by-folder-'));
  try {
    const file = join(dir, 'affected.json');
    const args = ['tools/nx/nx.mjs', 'affected', ...diff, '-t', QUICK_TESTS.join(','), `--explain=${file}`];
    execFileSync('node', args, { cwd: root, stdio: 'ignore' });
    const projects = loadProjects(root);
    const { DIGI_GATE_BASE: base, DIGI_GATE_HEAD: head } = process.env;
    const { local, left, untested } = localTests({
      affected: readExplain(file).affected ?? {},
      files: folderFiles(root, base, head),
      projects,
      named: JSON.parse(readFileSync(join(root, 'nx.json'), 'utf8')).namedInputs ?? {},
    });
    const note = untested.length ? `; ${untestedNote(untested)}` : '';
    console.log(`${BY_FOLDER} ${local.length} test tasks here, ${left} left to CI${note}`);
    const [first] = specs;
    const statics = { ...first, targets: first.targets.filter((t) => !QUICK_TESTS.includes(t)) };
    const tests = invocations(local, projects).map(([verb, ...rest]) => ({ verb, flags: [...rest, ...first.flags] }));
    return [statics, ...tests];
  } catch (error) {
    console.log(`${BY_FOLDER} ran wide: the query failed (${String(error.message).split('\n')[0]})`);
    return specs;
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
};
