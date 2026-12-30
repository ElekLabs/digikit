// The `dependentTasksOutputFiles` patterns of a device-test target (a device run, the no-op parent, a conformance cell) against the outputs of the tasks
// of its dependency closure. Nx hashes nothing for a pattern that matches no output, so a mistyped glob leaves the key silently without the bytes.
// A pattern must match a file output a producer declares: an output that is only a directory (no glob under it) fails closed, since a typo below it
// would pass; the producer declares its files (`dist/ports/*.dkport`, not `dist/ports`).
import { matchesGlob } from 'node:path';
import { overlap } from './key-overlap.mjs';

const WS = '{workspaceRoot}/';

// The tasks `project:target` reaches through `dependsOn`, itself excluded, as `{ project, outputs }` (a project name may hold `:` only before the target,
// so the last `:` splits).
const dependencyTasks = (nodes, dependencies, name, target) => {
  const projectNames = Object.keys(nodes);
  const seen = new Set();
  const visit = (project, tgt) => {
    const entries = nodes[project]?.data.targets?.[tgt]?.dependsOn ?? [];
    for (const entry of entries) {
      const spec = typeof entry === 'string' ? { target: entry } : entry;
      let [dep, depTarget] = [undefined, spec.target];
      if (depTarget.startsWith('^')) [depTarget, dep] = [depTarget.slice(1), 'dependencies'];
      else if (depTarget.includes(':')) {
        const at = depTarget.lastIndexOf(':');
        [dep, depTarget] = [[depTarget.slice(0, at)], depTarget.slice(at + 1)];
      }
      const projects = spec.projects ?? (spec.dependencies ? 'dependencies' : (dep ?? 'self'));
      const named = (Array.isArray(projects) ? projects : [projects]).flatMap((p) =>
        p === 'self'
          ? [project]
          : p === 'dependencies'
            ? (dependencies[project] ?? []).map((d) => d.target)
            : p.startsWith('tag:')
              ? projectNames.filter((n) => nodes[n].data.tags?.includes(p.slice(4)))
              : p.includes('*')
                ? projectNames.filter((n) => matchesGlob(n, p))
                : [p],
      );
      for (const next of named) {
        const id = `${next}:${depTarget}`;
        if (seen.has(id) || !nodes[next]?.data.targets?.[depTarget]) continue;
        seen.add(id);
        visit(next, depTarget);
      }
    }
  };
  visit(name, target);
  return [...seen].map((id) => {
    const at = id.lastIndexOf(':');
    const project = id.slice(0, at);
    return { project, outputs: nodes[project].data.targets[id.slice(at + 1)].outputs ?? [] };
  });
};

const outputGlobs = (outputs, node) =>
  outputs.map((o) => o.replace(WS, '').replace('{projectRoot}', node.data.root).replace('{projectName}', node.name));

export const outputPatternProblems = (nodes, dependencies) => {
  const problems = [];
  for (const [name, node] of Object.entries(nodes)) {
    for (const [target, config] of Object.entries(node.data.targets ?? {})) {
      if (!/^test-(device|conformance)/.test(target)) continue;
      const patterns = (config.inputs ?? [])
        .map((i) => i?.dependentTasksOutputFiles)
        .filter((p) => typeof p === 'string');
      if (!patterns.length) continue;
      const declared = dependencyTasks(nodes, dependencies, name, target).flatMap(({ project, outputs }) =>
        outputGlobs(outputs, nodes[project]),
      );
      for (const pattern of new Set(patterns)) {
        const hits = declared.map((o) => overlap(pattern, o));
        if (hits.includes(true)) continue;
        problems.push(
          hits.includes('below')
            ? `${name}:${target}: ${pattern} lies below a directory output (${declared.filter((_, i) => hits[i] === 'below').join(', ')}): declare the file outputs of the producer`
            : `${name}:${target}: no task it depends on declares an output that matches ${pattern}`,
        );
      }
    }
  }
  return problems;
};
