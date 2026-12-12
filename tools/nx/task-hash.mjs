// `node tools/nx/task-hash.mjs TASK [--targets T1,T2 --projects P1,P2] [--exclude-deps]`: the cache key (hash) Nx computes for TASK
// (`project:target`) in the task graph of a `run-many` over those targets and projects (default: the task alone, as `nx run`). No task
// runs; the outputs of dependency tasks are read as they are on disk, so run it after the dependencies were built. It shows that two
// ways of building the graph give one key, and what `--excludeTaskDependencies` takes out of it (docs/TESTING.md "Nx cache").
// The Nx daemon is off: with it on, the project graph and file hashes were stale and the tool printed old hashes after an edit.
import { createRequire } from 'node:module';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

process.env.NX_DAEMON = 'false';
const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const require = createRequire(resolve(root, 'package.json'));
const args = process.argv.slice(2);
const flag = (name) => (args.includes(name) ? args[args.indexOf(name) + 1] : undefined);
const task = args[0];
if (!task || task.startsWith('-')) {
  console.error(
    'usage: node tools/nx/task-hash.mjs project:target [--targets T1,T2 --projects P1,P2] [--exclude-deps]',
  );
  process.exit(2);
}
const at = task.lastIndexOf(':');
const [project, target] = [task.slice(0, at), task.slice(at + 1)];
const targets = flag('--targets')?.split(',') ?? [target];
const projects = flag('--projects')?.split(',') ?? [project];

const { createProjectGraphAsync } = require('nx/src/project-graph/project-graph');
const { createTaskGraph } = require('nx/src/tasks-runner/create-task-graph');
const { createTaskHasher } = require('nx/src/hasher/create-task-hasher');
const { readNxJson } = require('nx/src/config/nx-json');

const graph = await createProjectGraphAsync();
const nxJson = readNxJson(root);
const taskGraph = createTaskGraph(graph, {}, projects, targets, undefined, {}, args.includes('--exclude-deps'));
const node = taskGraph.tasks[task];
if (!node) {
  console.error(`task-hash: ${task} is not in the task graph (${Object.keys(taskGraph.tasks).length} tasks)`);
  process.exit(1);
}
const hasher = createTaskHasher(graph, nxJson, {});
const hash = await hasher.hashTask(node, taskGraph, process.env, root);
console.log(`${task} ${hash.value} (${Object.keys(taskGraph.tasks).length} tasks in the graph)`);
process.exit(0);
