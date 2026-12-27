// Which affected quick test tasks `mise run test:changed` runs here: those about a changed folder. The rest is left to CI, which runs them
// all for every PR (docs/TESTING.md "test:changed").
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { readExplain } from './explain.mjs';
import { invocations, loadProjects } from './test-subset.mjs';

export const QUICK_TESTS = ['test-host', 'test-host-c', 'python-tests', 'rust-tests'];

// The start of the line the gate prints and `test:changed` reads.
export const BY_FOLDER = 'gate: by folder:';

/**
 * Whether a declared input names a concrete folder or file, by its form: not when it starts at the repository root with a wildcard or brace
 * set, nor when it takes a whole top-level area (one folder, then `**` somewhere below).
 */
export const concretePattern = (pattern) => {
  const parts = pattern.replace('{workspaceRoot}/', '').split('/');
  const wild = parts.findIndex((part) => /[*?{[(]/.test(part));
  return wild < 0 || wild > 1 || (wild === 1 && !parts.includes('**'));
};

// The patterns a task declares itself, named inputs expanded, as `--explain` spells them. `^` and other projects' inputs are not its own.
export const ownPatterns = (inputs, named, root) =>
  inputs.flatMap((input) => {
    if (typeof input !== 'string') {
      if (input.fileset) return ownPatterns([input.fileset], named, root);
      return input.input && !input.projects && !input.dependencies ? ownPatterns([input.input], named, root) : [];
    }
    if (input.startsWith('{')) return [input.replace('{workspaceRoot}/', '').replace('{projectRoot}', root)];
    return input.startsWith('^') || input.startsWith('!') ? [] : ownPatterns(named[input] ?? [], named, root);
  });

/**
 * `affected`: task id -> reasons of `nx affected --explain`. Returns `{ local: pairs, left: number, wide: string | null }`; `wide` says why
 * every affected quick test runs: a changed dependency, or a file in no project that no test names concretely.
 */
export const localTests = ({ affected, projects, named }) => {
  const byName = new Map(projects.map((p) => [p.name, p]));
  const folders = projects.filter((p) => p.root !== '.').toSorted((a, b) => b.root.length - a.root.length);
  const owner = (file) => folders.find((p) => file.startsWith(`${p.root}/`))?.name;
  const pairs = [];
  const local = [];
  const attributed = new Set();
  const orphans = new Set();
  let wide = null;
  for (const [id, reasons] of Object.entries(affected)) {
    const at = id.indexOf(':');
    const pair = { project: id.slice(0, at), target: id.slice(at + 1) };
    const project = byName.get(pair.project);
    // Of the Rust crates the level `test` runs only the cached ones.
    if (pair.target === 'rust-tests' && !project.tags.includes('rust-cached')) continue;
    pairs.push(pair);
    const inputs = project.config[pair.target]?.inputs ?? ['default'];
    const own = new Set(ownPatterns(inputs, { ...named, ...project.namedInputs }, project.root));
    let mine = false;
    for (const { kind, file, pattern } of reasons) {
      if (/^(npm-package|moved-ecosystem|external-dependencies|lockfile)$/.test(kind))
        wide ??= `a dependency changed (${file ?? kind})`;
      if (!file) continue;
      const concrete = kind === 'input-file' && own.has(pattern) && concretePattern(pattern);
      if (concrete) attributed.add(file);
      if (!owner(file)) orphans.add(file);
      mine ||= concrete || owner(file) === pair.project;
    }
    if (mine) local.push(pair);
  }
  const unknown = [...orphans].find((file) => !attributed.has(file));
  if (unknown) wide ??= `${unknown} is in no project`;
  return { local: wide ? pairs : local, left: wide ? 0 : pairs.length - local.length, wide };
};

/**
 * The gate's commands with the quick tests narrowed: the static checks stay `affected`, the local tests become `run-many` calls. When the
 * query fails the commands stay as they are. `diff`: the diff arguments of the gate.
 */
export const byFolder = (specs, diff, root = process.cwd()) => {
  const dir = mkdtempSync(join(tmpdir(), 'by-folder-'));
  try {
    const file = join(dir, 'affected.json');
    const args = ['tools/nx/nx.mjs', 'affected', ...diff, '-t', QUICK_TESTS.join(','), `--explain=${file}`];
    execFileSync('node', args, { cwd: root, stdio: 'ignore' });
    const projects = loadProjects(root);
    const named = JSON.parse(readFileSync(join(root, 'nx.json'), 'utf8')).namedInputs ?? {};
    const { local, left, wide } = localTests({ affected: readExplain(file).affected ?? {}, projects, named });
    console.log(`${BY_FOLDER} ${local.length} test tasks here, ${left} left to CI${wide ? `; ran wide: ${wide}` : ''}`);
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
