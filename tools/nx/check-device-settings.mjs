// A device run costs minutes, so its key holds nothing that only an app or the workspace settings move (docs/TESTING.md "JS tool inputs").
// Fails when the inputs that Nx resolves for a device-level or test-dsp target (by the level of its name, tools/nx/test-levels.mjs) hold a
// file under apps/ or a general settings file of the root: package.json, pnpm-lock.yaml, pnpm-workspace.yaml, nx.json or a tsconfig.
// Hash the resolved packages as `externalDependencies`, or the part that matters as a `runtime` slice (tools/nx/package-slice.mjs).
// A tsconfig inside a package or test folder is that code's own. No test runs: the hash plan is read, not computed.
// Run it through its Nx task (`pnpm nx:pilot run workspace:device-settings`): it reads the graph the Nx run cached (tools/nx/project-graph.mjs).
import { createRequire } from 'node:module';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { readTaskGraph } from './project-graph.mjs';
import { levelOfTarget } from './test-levels.mjs';

process.env.NX_DAEMON = 'false';
const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const require = createRequire(resolve(root, 'package.json'));
const { createTaskGraph } = require('nx/src/tasks-runner/create-task-graph');
const { HashPlanInspector } = require('nx/src/hasher/hash-plan-inspector');

const FORBIDDEN = /^(apps\/.*|package\.json|pnpm-lock\.yaml|pnpm-workspace\.yaml|nx\.json|tsconfig[^/]*\.json)$/;

// The one place for an exception, each with its reason.
const EXCEPTIONS = {
  'nx.json': 'Nx hashes it into every task (ALWAYS_ON_FILES of its hash planner); no input can take it out',
  'tsconfig.base.json': 'Nx hashes the root tsconfig into every task (TsConfiguration)',
};

const graph = readTaskGraph(root);
const targets = Object.entries(graph.nodes).flatMap(([project, node]) =>
  Object.keys(node.data.targets ?? {})
    .filter((target) => {
      const level = levelOfTarget(project, target, node.data.tags ?? [])?.level;
      return level === 'e2e' || target.startsWith('test-dsp');
    })
    .map((target) => ({ project, target })),
);
const inspector = new HashPlanInspector(graph, root);
await inspector.init();
// One plan for all of them: `inspectTaskInputs` builds and plans a task graph per call.
const taskGraph = createTaskGraph(
  graph,
  {},
  [...new Set(targets.map((t) => t.project))],
  [...new Set(targets.map((t) => t.target))],
  undefined,
  {},
  false,
);
const inputs = inspector.inspector.inspectInputs(
  inspector.planner.getPlansReference(Object.keys(taskGraph.tasks), taskGraph),
);

const found = new Map();
for (const { project, target } of targets) {
  const id = `${project}:${target}`;
  if (!inputs[id]) throw new Error(`check-device-settings: Nx gave no inputs for ${id}`);
  for (const file of inputs[id].files)
    if (FORBIDDEN.test(file) && !(file in EXCEPTIONS)) found.set(file, [...(found.get(file) ?? []), id]);
}
for (const [file, ids] of found)
  console.error(`device-settings: ${file} is an input of ${ids.length} device-level targets, for example ${ids[0]}`);
if (found.size) process.exit(1);
console.log(`device-settings: ${targets.length} device-level targets hold no app file and no whole settings file`);
process.exit(0);
