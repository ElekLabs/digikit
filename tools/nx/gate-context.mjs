// What the ownership gate reads from the checkout besides the Nx graph (tools/nx/device-owners.mjs):
// the `users` of a firmware declaration file and the device a device file names.
import { readFileSync } from 'node:fs';
import { join, matchesGlob } from 'node:path';
import { parse } from 'smol-toml';
import { fileAtRef as gitShow } from './file-at-ref.mjs';
import { deviceShorts, filesOf } from './device-files.mjs';
import { canonical, portEntryUsers } from './port-entries.mjs';
import { indexAt, usesSource } from './port-uses-scan.mjs';
import { isWide, unionIndex } from './port-uses.mjs';
import { changedSets } from './device-tables.mjs';
import { localObjectBlob, objectsIndex } from './objects-index.mjs';
import { trackedObjects } from './tracked-objects.mjs';

const readIfThere = (path) => {
  try {
    return readFileSync(path, 'utf8');
  } catch {
    return undefined;
  }
};

/** The core objects (`.dko.json` and the sidecar of each) whose built bytes differ from the objects index at `base`; every one when the index
 * is unreadable, an object is not built, or the index lacks it. A stale build is caught by `objects-check` before the selection (docs/TESTING.md). */
export const changedObjectsAgainst = (root, base) => {
  const all = [...trackedObjects(root).keys()];
  let index;
  try {
    index = objectsIndex(root, base);
  } catch (error) {
    console.log(`gate: every object counts as changed: ${error.message.split('\n')[0]}`);
  }
  const changed = all.filter((path) => {
    const mine = localObjectBlob(root, path);
    return mine === undefined || index?.objects[path]?.object_blob !== mine;
  });
  return changed.flatMap((path) => [path, path.replace(/\.dko\.json$/, '.dko.prov.json')]);
};

const entriesOf = (text) =>
  text === undefined ? [] : Object.values(parse(text)).flatMap((v) => (Array.isArray(v) ? v : []));

const isGeneratedPort = (file, globs) =>
  file.startsWith('ports/') && globs.some(({ globs: g }) => g.some((glob) => matchesGlob(file, glob)));

/** `io.head` is a commit to read the changed files from instead of the working tree (DIGI_GATE_HEAD). `io` replaces the checkout reads in a test: `read(file)` (the file now, undefined when gone), `show(file)` (the file at `base`, undefined when absent),
 * `usesSourceAt(ref)` (what port-uses-scan.mjs reads at a ref, undefined for the working tree), `projects` (the Nx projects, for ownerOf), `deviceGlobs()`.
 * `{ portUsers(file), portEntries(file), deviceOf(file) }` for the checkout at `root`. `portUsers` lists the projects that use the
 * entries of a `ports/fw/<point>.toml` file (the use index, port-uses.mjs, never its `users`; empty when the file is gone); with `base` only the
 * entries that differ from the file at `base` count (a new, changed or removed declaration), the users of base and head united; `deviceOf` gives the short name of
 * the device a device file belongs to, or undefined. */
export const gateContext = (root, base, io = {}) => {
  const { head: headRef } = io;
  const {
    read = headRef ? (file) => gitShow(root, headRef, file) : (file) => readIfThere(join(root, file)),
    show = (file) => gitShow(root, base, file),
    projects = [],
    usesSourceAt = (ref) => usesSource(root, ref),
    deviceGlobs = () => deviceShorts(root).map((short) => ({ short, globs: filesOf(short, root) })),
  } = io;
  const globs = deviceGlobs();
  const uniq = (v, i, a) => a.indexOf(v) === i;
  // The use index of the head and of the base united (port-uses.mjs), built when the first entry needs it: name -> { users, wide }. A source
  // that does not parse leaves the index empty: every entry is then wide.
  let uses;
  const lookup = (name) => {
    if (!uses) {
      try {
        const at = [headRef, ...(base ? [base] : [])].map((ref) => indexAt(root, ref, projects, usesSourceAt(ref)));
        uses = unionIndex(...at);
      } catch {
        uses = new Map();
      }
    }
    const e = uses.get(name);
    return { users: e ? [...e.users] : [], wide: isWide(e) };
  };
  // The entries of a declaration file that are new, changed or removed against `base`.
  const changedEntries = (file) => {
    const text = read(file);
    if (text === undefined) return [];
    let entries = entriesOf(text);
    if (base) {
      const before = entriesOf(show(file));
      const was = new Set(before.map(canonical));
      const is = new Set(entries.map(canonical));
      entries = [...entries.filter((e) => !was.has(canonical(e))), ...before.filter((e) => !is.has(canonical(e)))];
    }
    return entries;
  };
  return {
    portUsers: (file) =>
      changedEntries(file)
        .flatMap((e) => (typeof e?.name === 'string' ? lookup(e.name).users : []))
        .filter(uniq),
    // A firmware declaration file that was deleted or does not parse, at the head or at the base: nobody can say what it changed.
    portWide: (file) => {
      try {
        const now = read(file);
        const before = base ? show(file) : undefined;
        if (now === undefined && before !== undefined) return true;
        entriesOf(now);
        entriesOf(before);
        return false;
      } catch {
        return true;
      }
    },
    // The devices the changed entries of a declaration file name (`devices = [...]`); an entry without the key serves every device.
    portDevices: (file) =>
      changedEntries(file)
        .flatMap((e) => (Array.isArray(e?.devices) ? e.devices : []))
        .filter(uniq),
    // A generated port file (a file of `ports/<dev>-<version>/`): { users, wide } of the entries that differ from `base`
    // (port-entries.mjs); undefined for any other file.
    portEntries: (file) => {
      if (!isGeneratedPort(file, globs)) return undefined;
      const head = read(file);
      if (head === undefined || base === undefined) return { users: [], wide: true };
      try {
        return portEntryUsers({ head, base: show(file), lookup });
      } catch {
        return { users: [], wide: true };
      }
    },
    // The core objects whose bytes differ from the objects index at `base` (`.dko.json` and `.dko.prov.json` paths: the outputs of `build-objects`),
    // or all of them when the index or the built objects cannot be had: an object that is not proved unchanged counts as changed.
    changedObjects: () => (io.changedObjects ?? changedObjectsAgainst)(root, base),
    deviceOf: (file) => globs.find(({ globs: g }) => g.some((glob) => matchesGlob(file, glob)))?.short,
    // What an edit of a device's own file changes: `{ sets: [names] }` when only `[patch_sets]` lists differ (none for a comment-only edit),
    // `{ wide: true }` for any other table, a parse error or a new file (device-tables.mjs); undefined for a companion or any other file.
    deviceSets: (file) => {
      if (!globs.some(({ globs: g }) => g[0] === file)) return undefined;
      const head = read(file);
      return head === undefined ? { wide: true } : changedSets(base === undefined ? undefined : show(file), head);
    },
  };
};
