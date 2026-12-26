// The core objects, their sidecars and origin notes must not change during a gate run (docs/TESTING.md "Object-gated selection"): `objects-check` does not depend on
// `build-objects`, so a stale object that `build-objects` rewrites while the gate runs would leave the gate green, and the object-gated selection
// (explain.mjs) would have compared a stale object. The gate records the state at its start and fails when a built object differs at the end.
// Objects and sidecars are not tracked (docs/LAYOUT.md "The objects store"): an object not built at the start is fetched or built by the run, which is no change.
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { sha256Of } from './digest.mjs';
import { trackedObjects } from './tracked-objects.mjs';

/** The core objects (the objects the module manifests declare) and their sidecars that exist now, and the hash of each file: a Map. */
export const objectState = (root) => {
  const files = [...trackedObjects(root).keys()].flatMap((o) => [
    o,
    o.replace(/\.dko\.json$/, '.dko.prov.json'),
    o.replace(/\.dko\.json$/, '.dko.origin.json'),
  ]);
  return new Map(
    files
      .filter((file) => existsSync(join(root, file)))
      .map((file) => [file, sha256Of(readFileSync(join(root, file)))]),
  );
};

/** The files that were in `before` and differ in `after` (rewritten or removed), sorted. */
export const changedObjects = (before, after) =>
  [...before.keys()].filter((f) => before.get(f) !== after.get(f)).toSorted();

/** The failure text for changed objects, or '' when none changed. */
export const objectChangeMessage = (changed) =>
  changed.length
    ? `gate: ${changed.length} core object file(s) changed during the run (a stale object was rebuilt):\n${changed.map((f) => `  ${f}`).join('\n')}\n` +
      'gate: rebuild them first (dist/patchkit/patchkit --root . build --tree runtime, and --tree services; for a fixture, build its module directory), then run the gate again.'
    : '';
