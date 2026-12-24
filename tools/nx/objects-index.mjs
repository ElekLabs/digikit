// The objects index of the merge base (docs/LAYOUT.md "The objects store"): which object, by `source_sha256` and blob id, every core object
// of a main commit is. The reader and its fallback rule are one implementation, `patchkit objects index` (packages/patchkit-object
// `objstore/index.rs`); this file only runs it. A tool that cannot have the index says so, so a selection never reads a wrong key.
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { sha1OfBlob } from './git-blob.mjs';

/** An Error that names its own remedy, for the callers that can tell people what to do (the gate, gate-context.mjs `GateStop`). */
const withRemedy = (message, remedy) => Object.assign(new Error(message), { remedy });
const BUILD_PATCHKIT = 'build patchkit: pnpm nx run patchkit:cli';

/** The index that stands for `rev` (the merge base with origin/main when undefined): `{ commit, objects: { path: { source_sha256, object_blob } } }`.
 * Throws with the reader's own message (what to do) when there is none, or when the patchkit binary is not built (`patchkit:cli`). */
export const objectsIndex = (root, rev) => {
  const bin = join(root, 'dist/patchkit/patchkit');
  if (!existsSync(bin))
    throw withRemedy(`${bin} is not built (nx run patchkit:cli): the objects index cannot be read`, BUILD_PATCHKIT);
  const r = spawnSync(bin, ['--root', root, 'objects', 'index', ...(rev ? [rev] : [])], {
    cwd: root,
    encoding: 'utf8',
    maxBuffer: 1 << 28,
  });
  if (r.status !== 0) {
    const message = `patchkit objects index${rev ? ` ${rev}` : ''}: ${r.stderr.trim()}`;
    // the reader's one message for "no index at that commit or near it" (objstore/index.rs); any other failure names no remedy
    throw r.stderr.includes('no objects index for')
      ? withRemedy(message, 'merge a newer origin/main (its objects index is missing at this ref)')
      : new Error(message);
  }
  return JSON.parse(r.stdout);
};

/** The key (`source_sha256`) of each core object of `paths` in the working tree, by the one rule (`patchkit objects keys`): the hash of the
 * sources now, else the key CI attested for this commit, else the merge base's index. Needs no index when the toolchain can hash.
 * `{ path: key }`; throws with patchkit's message when an object has none. */
export const objectKeys = (root, paths) => {
  if (!paths.length) return {};
  const bin = join(root, 'dist/patchkit/patchkit');
  if (!existsSync(bin)) throw new Error(`${bin} is not built (nx run patchkit:cli): the object keys cannot be read`);
  const r = spawnSync(bin, ['--root', root, 'objects', 'keys', ...paths], {
    cwd: root,
    encoding: 'utf8',
    maxBuffer: 1 << 28,
  });
  if (r.status !== 0) throw new Error(`patchkit objects keys: ${r.stderr.trim()}`);
  return JSON.parse(r.stdout);
};

/** The git blob id of the object file `path` in the working tree, or undefined when it is not built. */
export const localObjectBlob = (root, path) => {
  const file = join(root, path);
  return existsSync(file) ? sha1OfBlob(readFileSync(file)) : undefined;
};
