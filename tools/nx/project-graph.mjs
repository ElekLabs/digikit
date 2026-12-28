// The one owner of reading the Nx project graph from inside an Nx task (the checks `runtime-areas`, `device-keys`, `vitest-host`, `port-users`).
// A task runs while the outer Nx run holds the workspace-data lock, so it must not compute a graph of its own (`nx graph` waits on that lock):
// it reads the graph the outer run cached. A standalone tool (test-subset, changed-tests, rig-preflight, test-ledger) runs outside a task and keeps `nx graph`.
import { createRequire } from 'node:module';
import { join } from 'node:path';

// The graph (`nodes` by project name, `dependencies` by project name), from the cache of the enclosing Nx run.
export const readTaskGraph = (root) => {
  const { readCachedProjectGraph } = createRequire(join(root, 'package.json'))('@nx/devkit');
  const here = process.cwd();
  process.chdir(root);
  try {
    return readCachedProjectGraph();
  } catch (error) {
    throw new Error(
      `no cached Nx graph: run this check through its Nx task: \`pnpm nx:pilot run workspace:<task>\` (runtime-areas, device-keys, device-settings) (${error.message})`,
      { cause: error },
    );
  } finally {
    process.chdir(here);
  }
};

// The graph nodes by project name.
export const readTaskNodes = (root) => readTaskGraph(root).nodes;

// The projects of graph nodes, in the shape the selection tools use.
export const projectsOfNodes = (nodes) =>
  Object.values(nodes).map((n) => ({
    name: n.name,
    root: n.data.root,
    tags: n.data.tags ?? [],
    namedInputs: n.data.namedInputs ?? {},
    modulesUnderTest: n.data.implicitDependencies ?? [],
    targets: Object.keys(n.data.targets ?? {}),
    targetDeps: Object.fromEntries(Object.entries(n.data.targets ?? {}).map(([t, v]) => [t, v.dependsOn ?? []])),
    metadata: n.data.metadata,
    config: n.data.targets ?? {},
  }));

export const readTaskProjects = (root) => projectsOfNodes(readTaskNodes(root));
