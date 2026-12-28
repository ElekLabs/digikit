// Which affected quick test tasks `mise run test:changed` runs here, decided per changed file. The rest is left to CI, which runs them all
// for every PR (docs/TESTING.md "Which quick tests run here").
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { readExplain } from './explain.mjs';
import { isTestSource } from './test-source.mjs';
import { changedFiles, invocations, loadProjects } from './test-subset.mjs';

export const QUICK_TESTS = ['test-host', 'test-host-c', 'python-tests', 'rust-tests'];
// The start of the line the gate prints and `test:changed` reads.
export const BY_FOLDER = 'gate: by folder:';
// The root manifests and locks: a change of one is about no test.
const LOCKS = ['Cargo.lock', 'Cargo.toml', 'pnpm-lock.yaml', 'package.json'];

/**
 * Whether a declared input names a concrete folder or file, by its form: not when it starts at the repository root with a wildcard or brace
 * set, nor when it takes a whole top-level area (one folder, then `**` somewhere below). For a file in no project (`orphan`) the area is
 * concrete enough.
 */
export const concretePattern = (pattern, orphan = false) => {
  const parts = pattern.replace('{workspaceRoot}/', '').split('/');
  const wild = parts.findIndex((part) => /[*?{[(]/.test(part));
  return wild < 0 || wild > 1 || (wild === 1 && (orphan || !parts.includes('**')));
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
 * `affected`: task id -> reasons of `nx affected --explain`; `files`: the changed files. Returns `{ local: pairs, left: number,
 * wide: string | null, locks: string[] }`; `wide` says why every affected quick test runs, `locks` the changed files of `LOCKS`.
 */
export const localTests = ({ affected, files, projects, named }) => {
  const byName = new Map(projects.map((p) => [p.name, p]));
  const folders = projects.filter((p) => p.root !== '.').toSorted((a, b) => b.root.length - a.root.length);
  const tasks = Object.entries(affected).flatMap(([id, reasons]) => {
    const [project, target] = [id.slice(0, id.indexOf(':')), id.slice(id.indexOf(':') + 1)];
    const { root, tags, config, namedInputs } = byName.get(project);
    // Of the Rust crates the level `test` runs only the cached ones.
    if (target === 'rust-tests' && !tags.includes('rust-cached')) return [];
    const own = ownPatterns(config[target]?.inputs ?? ['default'], { ...named, ...namedInputs }, root);
    return [
      { pair: { project, target }, id, project, own: new Set(own), suite: tags.includes('contract-suite'), reasons },
    ];
  });
  const local = new Set();
  let wide = null;
  for (const file of files) {
    if (LOCKS.includes(file)) continue;
    const owner = folders.find((p) => file.startsWith(`${p.root}/`))?.name;
    const mine = tasks.filter((t) => t.project === owner);
    let picked;
    if (/\.test\.(tsx?|mjs)$/.test(file)) {
      picked = file.endsWith('.contract.test.ts') ? tasks.filter((t) => t.id === 'workspace:test-host') : mine;
    } else {
      const readers = tasks.filter((t) => t.reasons.some((r) => r.file === file));
      const names = (t) =>
        t.reasons.some((r) => r.file === file && t.own.has(r.pattern) && concretePattern(r.pattern, !owner));
      const doc = file.endsWith('.md') || file.startsWith('docs/');
      picked = doc
        ? readers.filter(names)
        : [...(mine.length ? mine : readers.filter(names)), ...readers.filter((t) => t.suite)];
      // py_select picks the Python tests from the diff itself.
      if (file.endsWith('.py')) picked.push(...tasks.filter((t) => t.id === 'tools:python-tests'));
      // A helper or a test of another level is under `tests/`: no reason to run wide.
      if (!picked.length && readers.length && !doc && !isTestSource(file)) wide ??= `no test is about ${file}`;
    }
    for (const t of picked) local.add(t.pair);
  }
  const all = tasks.map((t) => t.pair);
  return {
    local: wide ? all : all.filter((p) => local.has(p)),
    left: wide ? 0 : all.length - local.size,
    wide,
    locks: files.filter((f) => LOCKS.includes(f)),
  };
};

// The query and the decision for the diff of `base` to `head`; `file` takes the explain output.
export const evaluate = ({ root, diff, projects, file, base, head }) => {
  const args = ['tools/nx/nx.mjs', 'affected', ...diff, '-t', QUICK_TESTS.join(','), `--explain=${file}`];
  execFileSync('node', args, { cwd: root, stdio: 'ignore' });
  return localTests({
    affected: readExplain(file).affected ?? {},
    files: changedFiles(root, base, { head }).files,
    projects,
    named: JSON.parse(readFileSync(join(root, 'nx.json'), 'utf8')).namedInputs ?? {},
  });
};

/**
 * The gate's commands with the quick tests narrowed: the static checks stay `affected`, the local tests become `run-many` calls. When the
 * query fails the commands stay as they are. `diff`: the diff arguments of the gate.
 */
export const byFolder = (specs, diff, root = process.cwd()) => {
  const dir = mkdtempSync(join(tmpdir(), 'by-folder-'));
  try {
    const projects = loadProjects(root);
    const { DIGI_GATE_BASE: base, DIGI_GATE_HEAD: head } = process.env;
    const file = join(dir, 'affected.json');
    const { local, left, wide, locks } = evaluate({ root, diff, projects, file, base, head });
    const notes = [
      ...(wide ? [`ran wide: ${wide}`] : []),
      ...(locks.length && !wide ? [`${locks.join(', ')} changed: its other users left to CI`] : []),
    ];
    console.log([`${BY_FOLDER} ${local.length} test tasks here, ${left} left to CI`, ...notes].join('; '));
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
