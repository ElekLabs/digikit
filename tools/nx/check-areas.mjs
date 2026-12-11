// Check (the `runtime-areas` target of the workspace project, which `lint` depends on): the runtime area map (tools/nx/runtime-areas.json)
// is true to the repository.
//  - every tracked runtime file is in an area or host-proven (`node tools/nx/runtime-areas.mjs --check` says the same for one purpose);
//  - every test the map names is a device test of a project in the resolved Nx project graph, so no area selects nothing by a typo or after a rename;
//  - every local file test-subset.mjs imports is a selection file or a named shared helper (selection-files.mjs), so the list cannot drift.
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { checkComplete, danglingEntries, loadAreas } from './runtime-areas.mjs';
import { SELECTION_FILES, SHARED_HELPERS, importClosure } from './selection-files.mjs';

const root = fileURLToPath(new URL('../..', import.meta.url));
// The project graph the outer Nx run resolved, read from its cache (`.nx/workspace-data`): computing one here, inside a task,
// waits on the workspace-data lock that run holds. A standalone run reads the graph the last Nx command left.
const { readCachedProjectGraph } = createRequire(join(root, 'package.json'))('nx/src/project-graph/project-graph');
const projects = Object.values(readCachedProjectGraph().nodes).map((n) => ({
  name: n.name,
  targets: Object.keys(n.data.targets ?? {}),
  metadata: n.data.metadata,
}));
const areas = loadAreas();
const files = spawnSync('git', ['ls-files', '--cached', '--others', '--exclude-standard'], {
  cwd: root,
  encoding: 'utf8',
})
  .stdout.split('\n')
  .filter(Boolean);
const unclassified = checkComplete(files, areas);
const dangling = danglingEntries(areas, projects);
for (const f of unclassified.slice(0, 30))
  console.error(`runtime-areas: ${f} is in no area and not host-proven (add it to tools/nx/runtime-areas.json)`);
for (const d of dangling)
  console.error(`runtime-areas: area ${d.area} names ${d.entry}, which is no device test of the project graph`);
const unlisted = importClosure('tools/nx/test-subset.mjs', (f) => readFileSync(join(root, f), 'utf8')).filter(
  (f) => !SELECTION_FILES.includes(f) && !SHARED_HELPERS.includes(f),
);
for (const f of unlisted)
  console.error(
    `runtime-areas: test-subset.mjs imports ${f}, which is in neither SELECTION_FILES nor SHARED_HELPERS (tools/nx/selection-files.mjs)`,
  );
if (unclassified.length || dangling.length || unlisted.length) process.exit(1);
console.log(
  'runtime-areas: every runtime file is classified, every named test exists and every selection import is listed',
);
