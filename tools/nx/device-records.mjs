// The device-test records of a project: what each device test of the project needs, in one list. A test states it once, in its own file
// (`export const needs = deviceNeeds({ ... })`, read by `readNeeds`); a record of `metadata.runtimeAcceptance` in the project.json is the old form,
// still read for a test that has no block. A test with both is an error: nothing decides between them. Every reader of records goes through
// `records` here (the graph metadata of the plugin, device-targets.mjs, is built from it).
import { existsSync, globSync, readFileSync } from 'node:fs';
import { basename, dirname, join } from 'node:path';
import { hasNeeds, readNeeds } from './device-needs.mjs';
import { foldVariant } from '../../packages/test-support/src/device-needs.ts';

const SKIP = new Set(['node_modules', 'target', 'dist', 'out', '.git']);

// The device test files of the project at `root` (relative to it, sorted): below it, without the manual ones and without the files of a nested
// project (a folder with its own project.json). Scanned on every call: a long-lived Nx daemon must see a file or project added since.
export const deviceTestsUnder = (root) => {
  const exclude = (path) => SKIP.has(basename(path));
  const nested = globSync('**/project.json', { cwd: root, exclude })
    .map((f) => dirname(f).split('\\').join('/'))
    .filter((d) => d !== '.');
  return globSync('**/*.device.test.ts', { cwd: root, exclude })
    .map((f) => f.split('\\').join('/'))
    .filter((f) => !f.endsWith('.manual.device.test.ts') && !nested.some((d) => f.startsWith(`${d}/`)))
    .toSorted();
};

/**
 * The records of one device test file from its needs block: the needs with `files` the file itself. A block with `variants` gives one record per
 * variant (its devices as the variant wrote them, the shared needs folded in), the form the keys read per device.
 */
export const recordsOfNeeds = (file, needs) => {
  const { variants, ...shared } = needs;
  return variants
    ? variants.map((variant) => ({ files: [file], ...foldVariant(shared, variant) }))
    : [{ files: [file], ...shared }];
};

/**
 * The records of the project at `root` (absolute): the records of its project.json for tests with no block, and one record per device test
 * that has a block. Throws, naming the test, when a test has both.
 */
export const records = (root) => {
  const projectFile = join(root, 'project.json');
  const own = existsSync(projectFile)
    ? (JSON.parse(readFileSync(projectFile, 'utf8')).metadata?.runtimeAcceptance ?? [])
    : [];
  const out = [...own];
  const listed = new Set(own.flatMap((rec) => rec.files ?? []));
  for (const file of deviceTestsUnder(root)) {
    const text = readFileSync(join(root, file), 'utf8');
    if (!hasNeeds(join(root, file), text)) continue;
    if (listed.has(file))
      throw new Error(
        `${join(root, file)}: needs are declared in the file and in the runtimeAcceptance record of ${projectFile}: keep one`,
      );
    out.push(...recordsOfNeeds(file, readNeeds(join(root, file), text)));
  }
  return out;
};
