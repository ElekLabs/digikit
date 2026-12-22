// What the ownership gate reads from the checkout besides the Nx graph (tools/nx/device-owners.mjs):
// the `users` of a firmware declaration file and the device a device file names.
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { basename, join, matchesGlob } from 'node:path';
import { parse } from 'smol-toml';
import { fileAtRef as gitShow } from './file-at-ref.mjs';
import { deviceShorts, filesOf } from './device-files.mjs';
import { canonical, portEntryUsers } from './port-entries.mjs';
import { indexAt, usesSource } from './port-uses-scan.mjs';
import { isWide, unionIndex } from './port-uses.mjs';
import { changedSets } from './device-tables.mjs';

const readIfThere = (path) => {
  try {
    return readFileSync(path, 'utf8');
  } catch {
    return undefined;
  }
};

const git = (root, args) =>
  spawnSync('git', ['-C', root, ...args], { encoding: 'utf8', env: { ...process.env, LC_ALL: 'C' } });

/** The blob id of the object a sidecar names in the objects store (docs/LAYOUT.md "The objects store"), or undefined when the store does not hold it
 * (an unpublished object counts as different from any other). The branch is fetched once per process when the remote-tracking ref is missing. */
let fetched = false;
const storeBlob = (root, hash, name) => {
  const ref = `refs/remotes/${process.env.DIGI_OBJECT_REMOTE ?? 'origin'}/objects`;
  const spec = `${ref}:objects/${hash}/${name}`;
  if (!fetched && git(root, ['rev-parse', '--verify', '-q', ref]).status !== 0) {
    fetched = true;
    git(root, ['fetch', '--quiet', process.env.DIGI_OBJECT_REMOTE ?? 'origin', `+objects:${ref}`]);
  }
  const done = git(root, ['rev-parse', '--verify', '-q', spec]);
  return done.status === 0 ? done.stdout.trim() : undefined;
};

/** The blob id of the object a local build recorded under the hash of its sources (`out/cache/built-objects/<hash>/<name>`, written by
 * patchkit-build's BuiltObjects), or undefined when this machine has not compiled it. Never the loose file in the tree: nothing says which sources built it. */
const builtBlob = (root, hash, name) => {
  const path = join(root, 'out/cache/built-objects', hash, name);
  if (!existsSync(path)) return undefined;
  const done = git(root, ['hash-object', '--no-filters', '--', path]);
  return done.status === 0 ? done.stdout.trim() : undefined;
};

/** The id of the object a sidecar names: the published one, else the recorded one; undefined when neither is known. */
const objectId = (root, sidecarText, file, io) => {
  const hash = JSON.parse(sidecarText).source_sha256;
  const name = basename(file).replace(/\.dko\.prov\.json$/, '.dko.json');
  return (io.publishedObject ?? storeBlob)(root, hash, name) ?? (io.builtObject ?? builtBlob)(root, hash, name);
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
    // A committed object is its sidecar (`*.dko.prov.json`: the source hash that keys the object in the store); the object file is not tracked.
    // A sidecar whose old and new source hash name the same object bytes (published, else recorded by a local build under that hash) selects
    // nothing; a different or unknown object selects. The loose object file in the tree is never read.
    provenanceOnly: (file) => {
      if (!file.endsWith('.dko.prov.json')) return false;
      const [head, old] = [read(file), show(file)];
      if (head === undefined || old === undefined) return false;
      try {
        const mine = objectId(root, head, file, io);
        return mine !== undefined && mine === objectId(root, old, file, io);
      } catch {
        return false;
      }
    },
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

/** The changed files that select tests, and the sidecars of unchanged object bytes that select none (`ctx.provenanceOnly`). */
export const selectableChanges = (changed, ctx) => {
  const provenanceOnly = changed.filter((file) => ctx.provenanceOnly(file));
  return { files: changed.filter((file) => !provenanceOnly.includes(file)), provenanceOnly };
};
