// Areas of the runtime core (docs/TESTING.md "Runtime areas"). The data is tools/nx/runtime-areas.json: a product file below runtime/core
// selects the device tests of its areas (device-selection.mjs); a file in no area and not host-proven is an error (`checkComplete`).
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

// An entry file is `*` (all), a record file name, or a glob over the record file (`tests/shot-*-pool.device.test.ts`).
const matches = (f, file) => file === '*' || file === f || (/[*?]/.test(file) && matchesGlob(f, file));

/** The test records of a 'project:file' / 'project:*' entry: [{ project, file, dsp, targets }]; [] when it names none. `*` includes the test
 * projects in folders below the named project: a test beside its code runs with it. */
export const recordsOf = (entry, projects) => {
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

/** Entries of the map that name no test: [{ area, entry }]. The check keeps the map true to the project records. */
export const danglingEntries = (areas, projects) =>
  Object.entries(areas.areas).flatMap(([area, { tests }]) =>
    tests.filter((entry) => !recordsOf(entry, projects).length).map((entry) => ({ area, entry })),
  );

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
