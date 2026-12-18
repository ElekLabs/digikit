// The committed provenance sidecars must not change during a gate run (docs/TESTING.md "Object-gated selection"): `objects-check` does not depend on
// `build-objects`, so a stale object that `build-objects` rewrites while the gate runs would leave the gate green on a dirty tree, and
// the object-gated selection (explain.mjs) would have compared a stale object. The gate records the state at its start and fails when it differs.
// The objects themselves are not tracked (docs/LAYOUT.md "The objects store"); a sidecar names the build of its object.
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { sha256Of } from './digest.mjs';

/** The tracked sidecars of the committed objects (`**\/build/*.dko.prov.json`) and the hash of each file now (a missing file hashes as 'absent'): a Map. */
export const objectState = (root) => {
  const files = execFileSync('git', ['ls-files', '-z', '--cached', '--', ':(glob)**/build/*.dko.prov.json'], {
    cwd: root,
    encoding: 'utf8',
  })
    .split('\0')
    .filter(Boolean);
  return new Map(
    files.map((file) => {
      try {
        return [file, sha256Of(readFileSync(join(root, file)))];
      } catch {
        return [file, 'absent'];
      }
    }),
  );
};

/** The files whose state differs between two states (changed, new or removed), sorted. */
export const changedObjects = (before, after) =>
  [...new Set([...before.keys(), ...after.keys()])].filter((f) => before.get(f) !== after.get(f)).toSorted();

/** The failure text for changed objects, or '' when none changed. */
export const objectChangeMessage = (changed) =>
  changed.length
    ? `gate: ${changed.length} object sidecar(s) changed during the run (a stale object was rebuilt):\n${changed.map((f) => `  ${f}`).join('\n')}\n` +
      'gate: rebuild, publish the objects and commit the sidecars (dist/patchkit/patchkit --root . build --tree runtime, and --tree services; patchkit objects publish --push), then run the gate again.'
    : '';
