// Runtime areas of the merge gate (docs/TESTING.md "Runtime areas"). The data is tools/nx/runtime-areas.json: a changed runtime source
// file that matches an area selects the device tests of that area instead of every test that names the owning project; a runtime file
// in no area and not host-proven is an error (`checkComplete`; there is no full-suite fallback). Used by test-subset.mjs `--gate`.
import { spawnSync } from 'node:child_process';
import { readFileSync, realpathSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { leavesOf } from './device-owners.mjs';
import { matchesGlob } from './glob.mjs';

const DATA = fileURLToPath(new URL('./runtime-areas.json', import.meta.url));

export const loadAreas = (file = DATA) => JSON.parse(readFileSync(file, 'utf8'));

const any = (file, globs = []) => globs.some((g) => matchesGlob(file, g));

/** How a file is governed: { kind: 'area', areas: [names] } (every area whose globs match: a union) | { kind: 'host-proven' } |
 * { kind: 'unclassified' } | undefined (not a runtime-area file). An area match wins over `hostProven`. A `hostProven` file is host-proven
 * wherever it is (inside `scope` or not), unless `exclude` keeps it with ownership; inside `scope` a file in neither is unclassified. */
export const classify = (file, areas) => {
  const excluded = any(file, areas.exclude);
  const governed = any(file, areas.scope) && !excluded;
  if (governed && any(file, areas.testSources)) return { kind: 'host-proven' };
  const named = Object.entries(areas.areas)
    .filter(([, a]) => any(file, a.globs))
    .map(([name]) => name);
  if (named.length) return { kind: 'area', areas: named };
  if (!excluded && any(file, areas.hostProven)) return { kind: 'host-proven' };
  return governed ? { kind: 'unclassified' } : undefined;
};

/** The entries an area runs; '@all' is every entry of every other area, dependents included. `wide`: the area's `dependents` run too. */
export const entriesOf = (area, areas, wide = true) =>
  [...areas.areas[area].tests, ...(wide ? (areas.areas[area].dependents ?? []) : [])].flatMap((entry) =>
    entry === '@all'
      ? Object.entries(areas.areas)
          .filter(([name]) => name !== area)
          .flatMap(([name]) => entriesOf(name, areas))
      : [entry],
  );

/** How an area treats `file`: { wide, why }. An area with `dependents` narrows to its `tests` when the runtime-abi class (`abi()`, see
 * abi-class.mjs) is none or additive, or the file is in its `contractOnly` set; breaking and no classifier stay wide, and a classifier error is breaking (wide, and the conformance cells run). */
export const stanceOf = (area, file, areas, abi) => {
  const a = areas.areas[area];
  if (!a.dependents?.length) return { wide: true };
  if (any(file, a.contractOnly)) return { wide: false, why: 'service ABI table: the contract path' };
  const got = abi?.();
  if (!got) return { wide: true, why: 'no runtime-abi class: wide' };
  if (got.error)
    return {
      wide: true,
      why: `runtime-abi failed (${got.error}): treated as breaking (wide, with the conformance cells)`,
      breaking: true,
    };
  return { wide: got.runtime === 'breaking', why: `runtime ${got.runtime}`, breaking: got.runtime === 'breaking' };
};

// An entry file is `*` (all), a record file name, or a glob over the record file (`tests/shot-*-pool.device.test.ts`).
const matches = (f, file) => file === '*' || file === f || (/[*?]/.test(file) && matchesGlob(f, file));

/** The test records of a 'project:file' / 'project:*' entry: [{ project, file, dsp, targets }]; [] when it names none. `*` includes the test
 * projects in folders below the named project: a test beside its code runs with it. */
const recordsOf = (entry, projects) => {
  const at = entry.indexOf(':');
  const [name, file] = [entry.slice(0, at), entry.slice(at + 1)];
  const named = projects.find((p) => p.name === name);
  if (!named) return [];
  const nested = file === '*' && named.root ? projects.filter((p) => p.root?.startsWith(`${named.root}/`)) : [];
  const out = [];
  for (const project of [named, ...nested])
    for (const rec of project.metadata?.runtimeAcceptance ?? [])
      for (const f of rec.files ?? []) {
        if (!matches(f, file)) continue;
        const targets = leavesOf(f, project.targets);
        if (targets.length)
          out.push({
            project: project.name,
            file: f,
            dsp: rec.dsp ?? 'zero',
            targets,
            everyDevice: rec.everyDevice === true,
          });
      }
  return out;
};

/** Entries of the map that name no test: [{ area, entry }]. The host test keeps the map true to the project records. */
export const danglingEntries = (areas, projects) =>
  Object.keys(areas.areas).flatMap((area) =>
    entriesOf(area, areas)
      .filter((entry) => !recordsOf(entry, projects).length)
      .map((entry) => ({ area, entry })),
  );

/** Changed files -> { tests, governed: Set of files the areas decided, notes: lines the gate prints, breaking: a runtime-abi class of breaking widened an area }.
 * `tests` are { project, file, named: [], changed: [files], dsp, targets } as namedSelection returns. */
export const areaSelection = (projects, changed, areas = loadAreas(), abi) => {
  const byKey = new Map();
  const add = (rec, file, via) => {
    const key = `${rec.project}:${rec.file}`;
    const t = byKey.get(key) ?? { ...rec, named: [], changed: [], why: [] };
    t.named = [...new Set([...t.named, via])];
    t.changed = [...new Set([...t.changed, file])];
    t.why.push({ rule: 'area', file, detail: via.replace(/^area /, '') });
    byKey.set(key, t);
  };
  const governed = new Set();
  const notes = [];
  const hit = new Map(); // area -> files
  const stances = new Map(); // area -> the stance of its first changed file with `dependents` (one note per area)
  let breaking = false;
  const unclassified = [];
  const reasons = [];
  for (const file of changed) {
    const c = classify(file, areas);
    if (!c) continue;
    governed.add(file);
    if (c.kind === 'area') {
      reasons.push(`${file} -> area ${c.areas.join(', ')}`);
      for (const area of c.areas) {
        hit.set(area, [...(hit.get(area) ?? []), file]);
        const stance = stanceOf(area, file, areas, abi);
        if (stance.why && !stances.has(area)) stances.set(area, stance);
        breaking ||= stance.breaking === true;
        for (const entry of entriesOf(area, areas, stance.wide))
          for (const rec of recordsOf(entry, projects)) add(rec, file, `area ${area}`);
      }
    } else if (c.kind === 'unclassified') unclassified.push(file);
    else reasons.push(`${file} -> host-proven (no device test)`);
  }
  for (const [area, files] of hit) notes.push(`area ${area}: ${files.length} file(s), e.g. ${files[0]}`);
  for (const [area, { wide, why }] of stances)
    notes.push(
      `area ${area}: ${why}: ${wide ? 'its tests and dependents run' : 'its tests only, its dependents are left to the full tier'}`,
    );
  if (hit.has('image')) notes.push('area image: a whole-image file changed, so the tests of every area run');
  notes.push(...reasons);
  return { tests: [...byKey.values()], governed, notes, unclassified, breaking };
};

/** The tests of the platform areas that declare the changed port bindings: `mapped` is the `{ file, project }` list of ownershipSelection;
 * a `ports/` file mapped to a project whose root is a platform module selects that module's area (its `module.toml` stands for it).
 * Returns tests as areaSelection does, their `changed` naming the port file. */
export const portAreaSelection = (projects, mapped, areas = loadAreas()) => {
  const root = (name) => projects.find((p) => p.name === name)?.root;
  const stand = mapped
    .filter(({ file, project }) => file.startsWith('ports/') && root(project)?.startsWith('runtime/platform/'))
    .map(({ file, project }) => ({ file, stand: `${root(project)}/module.toml` }));
  const out = areaSelection(projects, [...new Set(stand.map((s) => s.stand))], areas);
  const from = (f) => stand.filter((s) => s.stand === f).map((s) => s.file);
  return {
    tests: out.tests.map((t) => ({
      ...t,
      changed: [...new Set(t.changed.flatMap(from))],
      why: t.why.flatMap((w) => from(w.file).map((file) => ({ rule: 'ports', file, detail: w.detail }))),
    })),
    notes: stand.length
      ? [...new Set(stand.map((s) => `${s.file} -> declaring area of ${s.stand.split('/').slice(0, 3).join('/')}`))]
      : [],
  };
};

// The folder a glob cannot leave: its segments up to the first with glob syntax, '' when the first one has some.
const literalRoot = (glob) => {
  const segments = glob.split('/');
  const magic = segments.findIndex((s) => /[*?[\]{}()]/.test(s));
  return segments.slice(0, magic < 0 ? segments.length : magic).join('/');
};

/** The repository files that `checkComplete` can fail: only a file in `scope` is ever unclassified, so git lists the folders `scope` starts in
 * (the whole tree when a scope glob starts with glob syntax). */
export const candidateFiles = (root, areas = loadAreas()) => {
  const roots = areas.scope.map(literalRoot);
  const listed = spawnSync(
    'git',
    ['ls-files', '--cached', '--others', '--exclude-standard', ...(roots.includes('') ? [] : ['--', ...roots])],
    { cwd: root, encoding: 'utf8' },
  );
  if (listed.status !== 0)
    throw new Error(`runtime-areas: git ls-files failed: ${listed.error?.message ?? listed.stderr}`);
  return listed.stdout.split('\n').filter(Boolean);
};

/** The files among `files` under the runtime scope that are in no area and not host-proven. */
export const checkComplete = (files, areas = loadAreas()) =>
  files.filter((f) => classify(f, areas)?.kind === 'unclassified');

if (
  process.argv[1] &&
  realpathSync(process.argv[1]) === fileURLToPath(import.meta.url) &&
  process.argv[2] === '--check'
) {
  const root = fileURLToPath(new URL('../..', import.meta.url));
  const bad = checkComplete(candidateFiles(root));
  if (bad.length) {
    console.error(
      `runtime-areas: ${bad.length} runtime file(s) in no area and not host-proven (add them to tools/nx/runtime-areas.json):`,
    );
    for (const f of bad.slice(0, 30)) console.error(`  ${f}`);
    process.exit(1);
  }
  console.log('runtime-areas: every runtime file is in an area or host-proven');
}
