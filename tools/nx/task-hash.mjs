// `node tools/nx/task-hash.mjs TASK [--targets T1,T2 --projects P1,P2] [--exclude-deps]`: the cache key (hash) Nx computes for TASK
// (`project:target`) in the task graph of a `run-many` over those targets and projects (default: the task alone, as `nx run`). No task
// runs; the outputs of dependency tasks are read as they are on disk, so run it after the dependencies were built. It shows that two
// ways of building the graph give one key, and what `--excludeTaskDependencies` takes out of it (docs/TESTING.md "Nx cache").
// `--details` prints the per-input breakdown (the hash of each input node and the command, as JSON) instead of one line; `--diff A B` (two files
// saved from `--details`) lists the inputs that differ (`+` only in B, `-` only in A, `~` changed) and needs no graph. Compare two lanes at one commit
// to find the inputs that are not reproducible (docs/TESTING.md "Nx cache").
// The Nx daemon is off: with it on, the project graph and file hashes were stale and the tool printed old hashes after an edit.
import { createRequire } from 'node:module';
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

process.env.NX_DAEMON = 'false';
const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const require = createRequire(resolve(root, 'package.json'));
const args = process.argv.slice(2);
const flag = (name) => (args.includes(name) ? args[args.indexOf(name) + 1] : undefined);
if (args[0] === '--diff') {
  const [a, b] = args.slice(1, 3).map((file) => JSON.parse(readFileSync(file, 'utf8')));
  const flat = (o, prefix = '', out = {}) => {
    for (const [k, v] of Object.entries(o ?? {}))
      if (v && typeof v === 'object') flat(v, `${prefix}${k}.`, out);
      else out[`${prefix}${k}`] = String(v);
    return out;
  };
  const [fa, fb] = [flat(a.details), flat(b.details)];
  console.log(`hash ${a.hash} vs ${b.hash}`);
  for (const k of [...new Set([...Object.keys(fa), ...Object.keys(fb)])].toSorted())
    if (fa[k] !== fb[k]) console.log(`${fa[k] === undefined ? '+' : fb[k] === undefined ? '-' : '~'} ${k}`);
  process.exit(0);
}
// `--tasks A,B,...`: the keys of several tasks in one graph, as one JSON object `{ task: hash | null }` (the gate explain reads it).
const many = flag('--tasks')?.split(',');
const task = many ? many[0] : args[0];
if (!task || task.startsWith('-')) {
  console.error(
    'usage: node tools/nx/task-hash.mjs project:target [--targets T1,T2 --projects P1,P2] [--exclude-deps] [--details]\n       node tools/nx/task-hash.mjs --diff A.json B.json',
  );
  process.exit(2);
}
const at = task.lastIndexOf(':');
const [project, target] = [task.slice(0, at), task.slice(at + 1)];
const split = (t) => [t.slice(0, t.lastIndexOf(':')), t.slice(t.lastIndexOf(':') + 1)];
const targets = flag('--targets')?.split(',') ?? (many ? [...new Set(many.map((t) => split(t)[1]))] : [target]);
const projects = flag('--projects')?.split(',') ?? (many ? [...new Set(many.map((t) => split(t)[0]))] : [project]);

const { createProjectGraphAsync } = require('nx/src/project-graph/project-graph');
const { createTaskGraph } = require('nx/src/tasks-runner/create-task-graph');
const { createTaskHasher } = require('nx/src/hasher/create-task-hasher');
const { readNxJson } = require('nx/src/config/nx-json');

const graph = await createProjectGraphAsync();
const nxJson = readNxJson(root);
const taskGraph = createTaskGraph(graph, {}, projects, targets, undefined, {}, args.includes('--exclude-deps'));
if (many) {
  const hasher = createTaskHasher(graph, nxJson, {});
  const out = {};
  for (const id of many) {
    const n = taskGraph.tasks[id];
    out[id] = n ? (await hasher.hashTask(n, taskGraph, process.env, root)).value : null;
  }
  console.log(JSON.stringify(out));
  process.exit(0);
}
const node = taskGraph.tasks[task];
if (!node) {
  console.error(`task-hash: ${task} is not in the task graph (${Object.keys(taskGraph.tasks).length} tasks)`);
  process.exit(1);
}
const hasher = createTaskHasher(graph, nxJson, {});
const hash = await hasher.hashTask(node, taskGraph, process.env, root);
if (args.includes('--details')) console.log(JSON.stringify({ task, hash: hash.value, details: hash.details }));
else console.log(`${task} ${hash.value} (${Object.keys(taskGraph.tasks).length} tasks in the graph)`);
process.exit(0);
