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
import { objectsIndex } from './objects-index.mjs';
import { storedObjects } from './tracked-objects.mjs';

const readIfThere = (path) => {
  try {
    return readFileSync(path, 'utf8');
  } catch {
    return undefined;
  }
};

const git = (root, args) =>
  spawnSync('git', ['-C', root, ...args], { encoding: 'utf8', env: { ...process.env, LC_ALL: 'C' } });

/** The blob id of the object the store holds under `hash` (docs/LAYOUT.md "The objects store"), or undefined when it does not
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

/** The id of the object built from the sources `hash`: the published one, else the recorded one; undefined when neither is known. */
const objectId = (root, hash, name, io) =>
  (io.publishedObject ?? storeBlob)(root, hash, name) ?? (io.builtObject ?? builtBlob)(root, hash, name);

/**
 * The core objects that changed against the base, decided by hash first. `heads`: path to the hash of the sources now (null: cannot be
 * computed here); `base`: path to `{ source_sha256, object_blob }` of the objects index at the merge base; `idOf(hash, name)`: the id of the
 * object built from `hash` (published, else recorded), undefined when unknown. Equal hashes are unchanged; different hashes are unchanged only
 * when both objects are known and have the same bytes; anything missing counts as changed (fail safe: a missing answer selects).
 */
export const changedObjectPaths = ({ paths, heads, base, idOf }) =>
  paths.filter((path) => {
    const head = heads[path];
    const was = base[path];
    if (typeof head !== 'string' || !was) return true;
    if (head === was.source_sha256) return false;
    const mine = idOf(head, basename(path));
    return mine === undefined || mine !== was.object_blob;
  });

/** The hash of the sources of each core object now, from `patchkit build --keys` (the build side computes it, no compile): path to hash, null
 * where it cannot be computed here. Throws when patchkit is not built. */
const headHashes = (root) => {
  const bin = join(root, 'dist/patchkit/patchkit');
  if (!existsSync(bin))
    throw new Error(`${bin} is not built (nx run patchkit:cli): the source hashes cannot be computed`);
  const heads = {};
  for (const tree of ['runtime', 'services']) {
    const r = spawnSync(bin, ['--root', root, 'build', '--keys', '--tree', tree], {
      cwd: root,
      encoding: 'utf8',
      maxBuffer: 1 << 28,
    });
    if (r.status !== 0) throw new Error(`patchkit build --keys --tree ${tree}: ${r.stderr.trim().split('\n')[0]}`);
    Object.assign(heads, JSON.parse(r.stdout));
  }
  return heads;
};

/** The core objects (`.dko.json` and its sidecar: the outputs of `build-objects`) that changed against the objects index at `base`, every one
 * when the index or the source hashes cannot be had (said once): a selection never rests on a missing answer. */
export const changedObjectsAgainst = (root, base, io = {}) => {
  // the core objects the index names; the fixtures' objects keep tracked sidecars, so their changes are file changes
  const paths = storedObjects(root);
  let changed = paths;
  try {
    const index = objectsIndex(root, base);
    changed = changedObjectPaths({
      paths,
      heads: headHashes(root),
      base: index.objects,
      idOf: (hash, name) => objectId(root, hash, name, io),
    });
  } catch (error) {
    console.warn(`gate: every object counts as changed: ${error.message.split('\n')[0]}`);
  }
  return changed.flatMap((path) => [path, path.replace(/\.dko\.json$/, '.dko.prov.json')]);
};

const entriesOf = (text) =>
  text === undefined ? [] : Object.values(parse(text)).flatMap((v) => (Array.isArray(v) ? v : []));

/** The declarations of a `ports/fw` file as { table, entry }: the table is the kind (`hook`, `fn`, ...), which `entriesOf` drops. */
const declsOf = (text) =>
  text === undefined
    ? []
    : Object.entries(parse(text)).flatMap(([table, v]) =>
        Array.isArray(v) ? v.map((entry) => ({ table, entry })) : [],
      );

// A `users` value that puts an entry into a service's port data (fwgen.rs `service_decls_with`: `core/services/*` and the test fixtures `test/*`).
const isServiceUser = (u) => typeof u === 'string' && (u.startsWith('core/services/') || u.startsWith('test/'));

/** The one owner of what in a `ports/fw` declaration can change a build, as `{ build, services }`. `build` is the entry without `doc` and `users`
 * (a hook keeps `users`: they decide an image hook from a service hook, fwgen.rs `image_hooks`); `services` is the sorted `users` that name a service,
 * whose port data the entry joins or leaves. Selection names who uses an entry from the use index (port-uses.mjs), never from `users`. */
const buildPart = ({ table, entry }) => {
  const { doc: _doc, users, ...rest } = entry;
  const list = Array.isArray(users) ? users : [];
  return {
    build: canonical(table === 'hook' ? { ...rest, users: list.toSorted() } : rest),
    services: list.filter(isServiceUser).toSorted(),
  };
};

/** The gate cannot decide a selection and says why: caught once by `stopOnGateError`, which prints the message and exits non-zero. */
export class GateStop extends Error {
  constructor(ref, cause) {
    const first = cause.message.split('\n')[0];
    super(
      `gate: a ports/fw entry changed but its users cannot be read: the port use index at ${ref} failed: ${first}` +
        (cause.remedy ? `\n  remedy: ${cause.remedy}` : ''),
    );
    this.name = 'GateStop';
    this.ref = ref;
    this.remedy = cause.remedy;
  }
}

/** Runs `fn`; a GateStop prints its message (no stack) and exits 2. The one place the callers of `gateContext` turn it into an exit. */
export const stopOnGateError = (fn) => {
  try {
    return fn();
  } catch (error) {
    if (!(error instanceof GateStop)) throw error;
    console.error(error.message);
    process.exit(2);
  }
};

const isGeneratedPort = (file, globs) =>
  file.startsWith('ports/') && globs.some(({ globs: g }) => g.some((glob) => matchesGlob(file, glob)));

/** `io.head` is a commit to read the changed files from instead of the working tree (DIGI_GATE_HEAD). `io` replaces the checkout reads in a test: `read(file)` (the file now, undefined when gone), `show(file)` (the file at `base`, undefined when absent),
 * `usesSourceAt(ref)` (what port-uses-scan.mjs reads at a ref, undefined for the working tree), `projects` (the Nx projects, for ownerOf), `deviceGlobs()`.
 * With `io.onUnreadable(devices, stop)` (the re-proof) `portUsers` does not throw: it names the devices of each changed entry whose users cannot be
 * read, and the caller must rerun those devices' tasks (reprove.mjs); `portEntries` names the device of its wide file the same way.
 * `{ portUsers(file), portEntries(file), deviceOf(file) }` for the checkout at `root`. `portUsers` lists the projects that use the
 * entries of a `ports/fw/<point>.toml` file (the use index, port-uses.mjs, never its `users`; empty when the file is gone; throws GateStop when an entry changed and the index cannot be built); with `base` only the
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
    onUnreadable,
  } = io;
  const globs = deviceGlobs();
  const uniq = (v, i, a) => a.indexOf(v) === i;
  // The use index of the head and of the base united (port-uses.mjs), built when the first entry needs it: name -> { users, wide }. When a ref's
  // index cannot be built, every lookup throws GateStop: a hand edit of an entry then has no users to select, so the gate stops instead of
  // selecting too few tests. The generated-port route catches it and counts the file wide (`portEntries`).
  let uses;
  let failure;
  const build = () => {
    const maps = [];
    for (const ref of [headRef, ...(base ? [base] : [])]) {
      try {
        maps.push(indexAt(root, ref, projects, usesSourceAt(ref)));
      } catch (error) {
        throw new GateStop(ref ?? 'the working tree', error);
      }
    }
    return unionIndex(...maps);
  };
  const lookup = (name) => {
    if (failure) throw failure;
    if (!uses) {
      try {
        uses = build();
      } catch (error) {
        failure = error;
        throw error;
      }
    }
    const e = uses.get(name);
    return { users: e ? [...e.users] : [], wide: isWide(e) };
  };
  // The entries of a declaration file that are new, changed or removed against `base`, and the services whose port data an entry joined or left:
  // `{ entries, services }`. An edit of `doc` or of the non-service `users` changes neither.
  const changes = (file) => {
    const text = read(file);
    if (text === undefined) return { entries: [], services: [] };
    const now = declsOf(text).map((d) => ({ ...d, ...buildPart(d) }));
    if (!base) return { entries: now.map((d) => d.entry), services: [] };
    const was = declsOf(show(file)).map((d) => ({ ...d, ...buildPart(d) }));
    const keyOf = (d) => `${d.table}\0${d.build}`;
    const wasKeys = new Set(was.map(keyOf));
    const nowKeys = new Set(now.map(keyOf));
    const entries = [...now.filter((d) => !wasKeys.has(keyOf(d))), ...was.filter((d) => !nowKeys.has(keyOf(d)))].map(
      (d) => d.entry,
    );
    // Same build part, other service users: the service's port data changes, so that service (not every user of the entry) is selected.
    // A fixture user (`test/*`) is no project: that entry counts as changed.
    const services = [];
    for (const d of now) {
      const before = was.find((w) => keyOf(w) === keyOf(d));
      if (!before || before.services.join() === d.services.join()) continue;
      const moved = [
        ...d.services.filter((u) => !before.services.includes(u)),
        ...before.services.filter((u) => !d.services.includes(u)),
      ];
      if (moved.some((u) => u.startsWith('test/'))) entries.push(d.entry);
      else services.push({ entry: d.entry, users: moved });
    }
    return { entries, services };
  };
  // The devices a declaration or a generated port file serves; all of them when it names none.
  const allOr = (devices) => (devices?.length ? devices : globs.map((g) => g.short));
  const usersOf = (entry) => {
    try {
      return lookup(entry.name).users;
    } catch (error) {
      if (!onUnreadable || !(error instanceof GateStop)) throw error;
      onUnreadable(allOr(entry.devices), error);
      return [];
    }
  };
  const deviceOf = (file) => globs.find(({ globs: g }) => g.some((glob) => matchesGlob(file, glob)))?.short;
  return {
    portUsers: (file) => {
      const { entries, services } = changes(file);
      return [
        ...entries.flatMap((e) => (typeof e?.name === 'string' ? usersOf(e) : [])),
        ...services.flatMap((s) => s.users),
      ].filter(uniq);
    },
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
    portDevices: (file) => {
      const { entries, services } = changes(file);
      return [...entries, ...services.map((s) => s.entry)]
        .flatMap((e) => (Array.isArray(e?.devices) ? e.devices : []))
        .filter(uniq);
    },
    // A generated port file (a file of `ports/<dev>-<version>/`): { users, wide } of the entries that differ from `base`
    // (port-entries.mjs); undefined for any other file.
    portEntries: (file) => {
      if (!isGeneratedPort(file, globs)) return undefined;
      const head = read(file);
      if (head === undefined || base === undefined) return { users: [], wide: true };
      try {
        return portEntryUsers({ head, base: show(file), lookup });
      } catch (error) {
        const device = deviceOf(file);
        if (error instanceof GateStop) onUnreadable?.(allOr(device && [device]), error);
        return { users: [], wide: true };
      }
    },
    // The core objects (`.dko.json` and `.dko.prov.json` paths: the outputs of `build-objects`) that changed against the objects index at `base`,
    // decided by the hash of the sources first, then the bytes; all of them when an answer is missing.
    changedObjects: () => (io.changedObjects ?? changedObjectsAgainst)(root, base, io),
    deviceOf,
    // What an edit of a device's own file changes: `{ sets: [names] }` when only `[patch_sets]` lists differ (none for a comment-only edit),
    // `{ wide: true }` for any other table, a parse error or a new file (device-tables.mjs); undefined for a companion or any other file.
    deviceSets: (file) => {
      if (!globs.some(({ globs: g }) => g[0] === file)) return undefined;
      const head = read(file);
      return head === undefined ? { wide: true } : changedSets(base === undefined ? undefined : show(file), head);
    },
  };
};
