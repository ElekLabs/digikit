// What a re-proof after main moved needs (`gate --explain --reprove-from SHA`): the device gate already ran the branch at SHA, so a task whose
// key moved is proved again only when the changes since SHA select it. Decision logic only; the selection and the keys come from test-subset.mjs.

import { isTestSource } from './test-source.mjs';

// The crates whose production code shapes the bytes of a built module without a change in the module's own folder.
const BUILDERS = [
  'packages/patchkit-build/', // compiles and links the sources; its canonical section order moved a `fini` (#1373)
  'packages/patchkit-object/', // the object format and the objects store
  'packages/dksharc/', // the DSP assembler and linker
  'packages/emulator/coldfire/', // the ColdFire encoder the object builds with
];
const PACKER = 'packages/patchkit-module/'; // packs content modules; their packs are in no index

/** Whether `file` is production code (a `.rs` file or a Cargo.toml, no test source) of a crate that shapes module bytes. */
export const isBuilderFile = (file) =>
  [...BUILDERS, PACKER].some((c) => file.startsWith(c)) && /(\.rs|\/Cargo\.toml)$/.test(file) && !isTestSource(file);

/**
 * Why a re-proof waives nothing, or undefined. `files`: the paths changed since the gated head. `before`, `after`: object path to blob id at the gated
 * head and at HEAD (`unreadable`: why one could not be read). `ownBuilder`: the branch itself changes the builder, which main's index does not hold.
 * No builder file in `files`: nothing. The packer: always (nothing shows that packed bytes stayed). Else an object whose bytes differ while nothing in
 * its own folder (`<folder>/build/x.dko.json`) changed: the builder moved it.
 */
export const builderMoved = ({ files, before, after, ownBuilder = false, unreadable }) => {
  const touched = files.filter(isBuilderFile);
  if (!touched.length) return undefined;
  const packer = touched.find((f) => f.startsWith(PACKER));
  if (packer) return `the packer changed (${packer}); packs are in no index`;
  if (ownBuilder) return `the branch changes the builder (${touched[0]}), which main's objects index does not hold`;
  if (unreadable) return `the objects index could not be read (${unreadable})`;
  const moved = Object.keys(after).find((o) => {
    const folder = o.replace(/build\/[^/]+$/, '');
    return before[o] !== after[o] && !files.some((f) => f.startsWith(folder));
  });
  return moved && `the builder moved ${moved} (${touched[0]}) with its folder untouched`;
};

/** The `tasks` that may not be waived because the users of a changed port entry of `devices` could not be read: all but the tasks of another device
 * of `all` (`...--<device>`). A task that names no device may boot any, so it is one of them. None when `devices` is empty. */
export const unreadableTasks = ({ tasks, devices, all }) =>
  devices.length ? tasks.filter((id) => !all.some((d) => !devices.includes(d) && id.endsWith(`--${d}`))) : [];

/** The one line that says so; `count`: how many of those tasks have a moved key. */
export const unreadableLine = ({ devices, all, count, stop }) =>
  `test:subset: ${stop.message.split('\n')[0].replace(/^gate: /, '')}\n  ${count} tasks of ${devices.join(' ')} with a moved key rerun for that reason` +
  (all.every((d) => devices.includes(d))
    ? '. That is every device: a full rerun of the moved keys, nothing waived; next: node tools/nx/gate.mjs --tier merge'
    : '');

/**
 * `{ rerun, proven }` over `tasks`. A task reruns when its key could not be computed (`unkeyed`: cold lanes over-prove, never skip) or its cache status is unknown (`unknown`: a lookup that could not tell), or when
 * its key definitely moved (`moved`: a known miss, never an unknown status) and the selection since the gated head (`selectedSince`) holds it. Any other task needs nothing: it either kept its
 * key, or the gate already proved it and nothing since selects it (`proven` holds those whose key moved).
 */
export const splitReprove = ({ tasks, moved, selectedSince, unkeyed = new Set(), unknown = new Set() }) => {
  const rerun = [];
  const proven = [];
  for (const id of tasks) {
    if (unkeyed.has(id) || unknown.has(id) || (moved.has(id) && selectedSince.has(id))) rerun.push(id);
    else if (moved.has(id)) proven.push(id);
  }
  return { rerun, proven };
};

/** The report lines for the tasks the gate proved already: a count and the short sha, the list under `why`. */
export const provenLines = (proven, sha, why = false) =>
  !proven.length
    ? []
    : why
      ? proven.map((id) => `  reproved by the gate at ${sha}: ${id}`)
      : [`test:subset: ${proven.length} tasks reproved by the gate at ${sha} (--why lists them)`];

/**
 * The commit a re-proof starts from: `{ commit }` (full sha) or `{ error }`. `passed`: passedGates' list, newest first; `from`: the commit asked
 * for, or undefined for the newest passed one that is an ancestor of HEAD. Effects come in: `full(ref)` the full sha or null, `isAncestor(sha)`.
 */
export const gatedHead = ({ passed, from, full, isAncestor }) => {
  const held = passed.length
    ? `the history holds passed gates at ${passed
        .slice(0, 5)
        .map((p) => p.commit)
        .join(', ')}`
    : 'the history holds no passed gate';
  if (from === undefined) {
    for (const { commit } of passed) {
      const sha = full(commit);
      if (sha && isAncestor(sha)) return { commit: sha };
    }
    return {
      error: `gate: no passed device gate is recorded for an ancestor of HEAD (${held}); run the gate or pass --reprove-from <commit>`,
    };
  }
  const sha = full(from);
  if (!sha) return { error: `gate: --reprove-from ${from} does not resolve to a commit` };
  if (!passed.some((p) => sha.startsWith(p.commit)))
    return { error: `gate: no passed device gate (level all or merge, exit status 0) is recorded at ${from}; ${held}` };
  if (!isAncestor(sha)) return { error: `gate: --reprove-from ${from} is not an ancestor of HEAD` };
  return { commit: sha };
};
