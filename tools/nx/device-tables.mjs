// The tables of a device file (`devices/<stem>.toml`) as the gate and the keys see them: the profile (every table but `patch_sets`) and the
// patch sets, one by one; the capabilities (`[capabilities]`), one by one, for the selection. A device test depends on the sets its record declares (`patchSets` of a runtimeAcceptance record, default
// `["emulator"]`), so an edit of one set moves only the tests that boot or read it (docs/TESTING.md "Patch sets in keys and selection").
// Pure: texts in, decisions out; the callers (gate-context.mjs, device-images.mjs, device-tests.mjs) do the I/O.
import { createHash } from 'node:crypto';
import { parse } from 'smol-toml';
import { canonical } from './port-entries.mjs';

/** The sets a record boots or reads: `patchSets`, else the emulator set the harness boots by default. */
export const DEFAULT_PATCH_SETS = ['emulator'];
export const patchSetsOf = (rec) => rec.patchSets ?? DEFAULT_PATCH_SETS;

/**
 * The capabilities every device test reads through the harness: the rig reads `card` (the live card) and `dsp` (the firmware inputs) for every device
 * run, so every record has them. A record declares the others it reads itself, `capabilities: [..]` (names of `[capabilities]` of the device files);
 * `check-keys.mjs` fails when the declared names differ from the names the record's import closure reads through the typed reader of the device data.
 */
export const HARNESS_CAPABILITIES = ['card', 'dsp'];
export const capabilitiesOf = (rec) => [...new Set([...HARNESS_CAPABILITIES, ...(rec.capabilities ?? [])])].sort();

/** `text` -> its tables as a plain object (smol-toml). Throws on a parse error. */
export const tablesOf = (text) => parse(text);

const profileOf = (tables) => Object.fromEntries(Object.entries(tables).filter(([name]) => name !== 'patch_sets'));
// What only an edit of the device's own tables beyond these two makes wide: the sets and the capabilities are read one by one.
const wideOf = (tables) =>
  Object.fromEntries(Object.entries(tables).filter(([name]) => name !== 'patch_sets' && name !== 'capabilities'));

/** sha256 (hex) of the canonical JSON of every table except `patch_sets`: a comment, whitespace or key order edit leaves it alone. */
export const profileDigest = (text) =>
  createHash('sha256')
    .update(canonical(profileOf(tablesOf(text))))
    .digest('hex');

/**
 * What an edit of a device file changes: `{ sets: [names], capabilities: [names] }` when every differing table is `patch_sets` or `capabilities` (the
 * names of the sets added, removed or whose list differs, a list compared in order, a reorder is a change of that set; the names of the capabilities
 * added, removed or whose word differs), both empty for a comment-only edit, else `{ wide: true }`. A parse error and an absent base (a new file) are wide.
 * A changed capability that `readOutsideTs(name)` says non-TypeScript code reads (Rust, C, Python: the device profile of the emulator, patchkit, tools) is wide as well:
 * only a name read solely through the typed TypeScript reader is selected by the records that declare it. `readOutsideTs` defaults to none; `wideOf` is the one place of the rule.
 */
export const changedSets = (base, head, readOutsideTs = () => false) => {
  let a;
  let b;
  try {
    if (base === undefined || base === null || head === undefined || head === null) return { wide: true };
    a = tablesOf(base);
    b = tablesOf(head);
  } catch {
    return { wide: true };
  }
  if (canonical(wideOf(a)) !== canonical(wideOf(b))) return { wide: true };
  const differing = (was = {}, is = {}) =>
    [...new Set([...Object.keys(was), ...Object.keys(is)])]
      .sort()
      .filter((name) => canonical(was[name]) !== canonical(is[name]));
  const capabilities = differing(a.capabilities, b.capabilities);
  if (capabilities.some(readOutsideTs)) return { wide: true };
  return { sets: differing(a.patch_sets, b.patch_sets), capabilities };
};

/** Whether a record that declares `declared` (patch sets, or capabilities) meets a change of the names `changed`. */
export const meetsSets = (declared, changed) => declared.some((set) => changed.includes(set));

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

/** Throws when a record declares a capability no device file has, or a malformed `capabilities` (a list of unique names). `known`: the names of all device files. */
export const checkCapabilities = (rec, known, owner) => {
  if (rec.capabilities === undefined) return;
  const list = rec.capabilities;
  if (!Array.isArray(list) || list.some((c) => typeof c !== 'string') || new Set(list).size !== list.length)
    throw new Error(`${owner}: capabilities must be a list of unique capability names`);
  const unknown = list.filter((name) => !known.includes(name));
  if (unknown.length)
    throw new Error(
      `${owner}: capabilities names ${unknown.join(', ')}, which no devices/*.toml has (known: ${known.join(', ')})`,
    );
};
