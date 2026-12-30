// Run it through its Nx task (`pnpm nx:pilot run workspace:test-levels`): it reads the graph the Nx run cached (tools/nx/project-graph.mjs).
// Check (a dependency of `lint`): every target whose command runs cargo test, nextest, Vitest or pytest has a level in tools/nx/test-levels.mjs
// (test, integration or e2e, or a `gate` reason; a wrapper script that spawns a runner is not seen), so a level run (`mise run test`, `test:integration`, `test:e2e`) selects it and `test:changed` names it.
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { readTaskProjects } from './project-graph.mjs';
import { unplacedTestTargets } from './test-levels.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const projects = readTaskProjects(root);
const unplaced = unplacedTestTargets(projects);
if (unplaced.length) {
  console.error(
    `${unplaced.join('\n')}\nthese targets run tests and have no level: name the target in TARGET_LEVELS of tools/nx/test-levels.mjs (test, integration or e2e)`,
  );
  process.exit(1);
}
console.log(`test levels: every target that runs tests has a level (${projects.length} projects)`);
