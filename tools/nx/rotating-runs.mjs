// The rotating extra runs of the full tier (docs/TESTING.md "Rotating extra runs"; decision 13 of docs/plans/one-to-one-declarations.md): every
// normal gate also runs `rotatingRuns` (config/gate.json, 0: off) device runs of the whole tier, so the rerun after main moved and the
// narrow selections leave no device run unrun for long. The device runs sit in a ring sorted by the sha1 of their id (`project:target`, which holds the
// test's stem, not its path: a moved file keeps its place); the gate's position is the number of first-parent commits up to the merge base,
// so successive merges take successive windows and the ring is covered in total/rotatingRuns merges.
//   node tools/nx/rotating-runs.mjs [--coverage [N]] [--base REF]      the device runs of the next window; coverage of the last N gates
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawnSync } from 'node:child_process';
import { DEVICES } from './device-owners.mjs';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');
const LEAF = new RegExp(`^test-device--(?:.+--)?(?:${DEVICES.join('|')})$`);

/** The window size from config/gate.json (0: off). */
export const rotatingSize = (root = ROOT) =>
  JSON.parse(readFileSync(join(root, 'config/gate.json'), 'utf8')).rotatingRuns ?? 0;

/** Every device run of the graph (`project:test-device--<stem>--<dev>`), `exclude`d projects left out, as the ring: sorted by id hash. */
export const ringOf = (projects, exclude = []) =>
  projects
    .filter((p) => !exclude.includes(p.name))
    .flatMap((p) => (p.targets ?? []).filter((t) => LEAF.test(t)).map((t) => `${p.name}:${t}`))
    .map((id) => [createHash('sha1').update(id).digest('hex'), id])
    .sort()
    .map(([, id]) => id);

/** The window of `size` device runs of `ring` at gate `position` (wraps; a window never repeats a device run). */
export const windowOf = (ring, position, size) => {
  if (!ring.length || size <= 0) return [];
  const n = Math.min(size, ring.length);
  return Array.from({ length: n }, (_, i) => ring[(position * size + i) % ring.length]);
};

/** The gate position of `commit`: first-parent commits up to it. `DIGI_ROTATION_SEED` (a sha) replaces it by its first 8 hex digits, so a
 * plan replay with synthetic commits stays deterministic (as the rotation slice does). */
export const positionOf = (root, commit, env = process.env) => {
  if (env.DIGI_ROTATION_SEED) return parseInt(env.DIGI_ROTATION_SEED.slice(0, 8), 16);
  const done = spawnSync('git', ['rev-list', '--count', '--first-parent', commit], { cwd: root, encoding: 'utf8' });
  if (done.status !== 0) throw new Error(`git rev-list ${commit} failed: ${done.stderr}`);
  return Number(done.stdout);
};

/** What the last `gates` gates covered: `{ covered, total, never, gatesToCover }`. `position`: the next gate's position. */
export const coverage = (ring, position, size, gates) => {
  const seen = new Set();
  for (let g = 1; g <= gates; g++) for (const id of windowOf(ring, position - g, size)) seen.add(id);
  return {
    covered: seen.size,
    total: ring.length,
    never: ring.filter((id) => !seen.has(id)),
    gatesToCover: size > 0 ? Math.ceil(ring.length / size) : Infinity,
  };
};

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const { loadProjects } = await import('./test-subset.mjs');
  const args = process.argv.slice(2);
  const at = args.indexOf('--coverage');
  const gates = at >= 0 ? Number(args[at + 1] ?? 20) || 20 : 0;
  const baseAt = args.indexOf('--base');
  const base = baseAt >= 0 ? args[baseAt + 1] : (process.env.DIGI_GATE_BASE ?? 'origin/main');
  const size = rotatingSize(ROOT);
  const ring = ringOf(loadProjects(ROOT), ['gate-device-check-basic']);
  // `position` of the next gate on `base`, as test-subset computes it from the merge base of base and HEAD.
  const merge = spawnSync('git', ['merge-base', base, 'HEAD'], { cwd: ROOT, encoding: 'utf8' }).stdout.trim() || base;
  const position = positionOf(ROOT, merge);
  if (!gates) {
    console.log(`rotating extra runs: ${size} of ${ring.length} device runs, position ${position}`);
    for (const id of windowOf(ring, position, size)) console.log(`  rotating ${id}`);
  } else {
    const c = coverage(ring, position, size, gates);
    console.log(
      `rotating extra runs: the last ${gates} gates covered ${c.covered} of ${c.total} device runs (the ring is covered in ${c.gatesToCover} gates)`,
    );
    if (c.never.length)
      console.log(
        `  not covered: ${c.never.slice(0, 40).join(' ')}${c.never.length > 40 ? ` +${c.never.length - 40}` : ''}`,
      );
  }
}
