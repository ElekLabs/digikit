// The tables of a device file (`devices/<stem>.toml`) as the gate and the keys see them: the profile (every table but `patch_sets`) and the
// patch sets, one by one. A device test depends on the sets its record declares (`patchSets` of a runtimeAcceptance record, default
// `["emulator"]`), so an edit of one set moves only the tests that boot or read it (docs/TESTING.md "Patch sets in keys and selection").
// Pure: texts in, decisions out; the callers (device-images.mjs, device-tests.mjs) do the I/O.
import { createHash } from 'node:crypto';
import { parse } from 'smol-toml';

/** JSON text of `v` with the keys sorted at every depth: two entries are equal exactly when every nested value is. */
export const canonical = (v) =>
  JSON.stringify(v, (_, x) =>
    x && typeof x === 'object' && !Array.isArray(x)
      ? Object.fromEntries(
          Object.keys(x)
            .toSorted()
            .map((k) => [k, x[k]]),
        )
      : x,
  );

/** The sets a record boots or reads: `patchSets`, else the emulator set the harness boots by default. */
export const DEFAULT_PATCH_SETS = ['emulator'];
export const patchSetsOf = (rec) => rec.patchSets ?? DEFAULT_PATCH_SETS;

/** `text` -> its tables as a plain object (smol-toml). Throws on a parse error. */
const tablesOf = (text) => parse(text);

const profileOf = (tables) => Object.fromEntries(Object.entries(tables).filter(([name]) => name !== 'patch_sets'));

/** sha256 (hex) of the canonical JSON of every table except `patch_sets`: a comment, whitespace or key order edit leaves it alone. */
export const profileDigest = (text) =>
  createHash('sha256')
    .update(canonical(profileOf(tablesOf(text))))
    .digest('hex');

/**
 * Throws when a record declares a set that no device file has, or a malformed `patchSets` (a non-empty list of unique names).
 * `known`: the set names of all device files. `owner`: where the record is, for the message.
 */
export const checkPatchSets = (rec, known, owner) => {
  if (rec.patchSets === undefined) return;
  const list = rec.patchSets;
  if (
    !Array.isArray(list) ||
    !list.length ||
    list.some((s) => typeof s !== 'string') ||
    new Set(list).size !== list.length
  )
    throw new Error(`${owner}: patchSets must be a non-empty list of unique patch set names`);
  const unknown = list.filter((set) => !known.includes(set));
  if (unknown.length)
    throw new Error(
      `${owner}: patchSets names ${unknown.join(', ')}, which no devices/*.toml has (known: ${known.join(', ')})`,
    );
};
