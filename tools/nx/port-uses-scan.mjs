// The files port-uses.mjs reads, at a git ref or in the working tree: the ports/fw declarations and every candidate name in the tracked
// files outside the declarations and the documentation (one `git grep`).
import { spawnSync } from 'node:child_process';
import { existsSync, globSync, readFileSync } from 'node:fs';
import { basename, join } from 'node:path';
import { fileAtRef } from './file-at-ref.mjs';
import { ownerOf } from './device-owners.mjs';
import { TOKEN_PATTERN, buildIndex, declarations } from './port-uses.mjs';
import { objectsIndex } from './objects-index.mjs';
import { trackedObjects } from './tracked-objects.mjs';

// Prose (docs, markdown), the generated ports and bindings, build output and the selection tooling itself (tools/nx: its baseline and test
// fixtures name entries without reading them) are not readers. Other tools, packages and test objects are.
const EXCLUDE = [
  ':(exclude)tools/nx',
  ':(exclude)ports',
  ':(exclude)docs',
  ':(exclude)dist',
  ':(exclude)out',
  ':(exclude)*.md',
  ':(exclude)pnpm-lock.yaml',
];

const SIDECAR = /\/build\/[^/]+\.dko\.prov\.json$/;

/**
 * The core objects are not in the tree (docs/LAYOUT.md "The objects store"): the sidecar of each (a local build's, or the index of the merge base
 * with main, or of `ref`) names the build, and the store (the `objects` branch) holds its text. `{ spec, repoPath }` per object: the path in the
 * store, and where the object belongs in the repository (which names its owner project). The fixtures' sidecars are tracked and read as such.
 * The branch is fetched once per process when its remote-tracking ref is missing.
 */
let fetched = false;
const storeObjects = (git, root, ref) => {
  const remote = process.env.DIGI_OBJECT_REMOTE ?? 'origin';
  const tracking = `refs/remotes/${remote}/objects`;
  const fetchStore = () => {
    fetched = true;
    const done = git('fetch', '--quiet', remote, `+objects:${tracking}`);
    if (done.status !== 0)
      throw new Error(
        `the objects store is not readable (git fetch ${remote} objects failed: ${done.stderr.trim()}); the use index would miss every object user`,
      );
  };
  if (!fetched && git('rev-parse', '--verify', '-q', tracking).status !== 0) fetchStore();
  const sidecars =
    ref === undefined
      ? git('ls-files', '-z', '--cached')
          .stdout.split('\0')
          .filter((f) => SIDECAR.test(`/${f}`))
      : git('ls-tree', '-r', '--name-only', ref)
          .stdout.split('\n')
          .filter((f) => SIDECAR.test(`/${f}`));
  const hashes = new Map();
  for (const sidecar of sidecars) {
    const text = ref === undefined ? readFileSync(join(root, sidecar), 'utf8') : fileAtRef(root, ref, sidecar);
    const hash = JSON.parse(text ?? '{}').source_sha256;
    if (typeof hash === 'string') hashes.set(sidecar.replace(/\.dko\.prov\.json$/, '.dko.json'), hash);
  }
  // the other core objects: a local build's sidecar (untracked, working tree only), else the index of the merge base (of `ref` when given)
  const rest = [...trackedObjects(root).keys()].filter((p) => !hashes.has(p));
  if (rest.length) {
    let index;
    for (const repoPath of rest) {
      const local = ref === undefined ? join(root, repoPath.replace(/\.dko\.json$/, '.dko.prov.json')) : undefined;
      if (local && existsSync(local)) {
        hashes.set(repoPath, JSON.parse(readFileSync(local, 'utf8')).source_sha256);
        continue;
      }
      index ??= objectsIndex(root, ref);
      const entry = index.objects[repoPath];
      if (entry) hashes.set(repoPath, entry.source_sha256);
    }
  }
  const out = [...hashes].map(([repoPath, hash]) => ({ spec: `objects/${hash}/${basename(repoPath)}`, repoPath }));
  return { tracking, objects: out, fetchStore: () => !fetched && (fetchStore(), true) };
};

/** { declarations: [{ file, text }], hits: [{ file, token }], generated: { file: project } } at `ref` (the working tree, tracked and new files, when undefined). */
export const usesSource = (root, ref) => {
  const git = (...args) =>
    spawnSync('git', args, { cwd: root, encoding: 'utf8', maxBuffer: 1 << 30, env: { ...process.env, LC_ALL: 'C' } });
  let files;
  let read;
  if (ref === undefined) {
    files = globSync('ports/fw/**/*.toml', { cwd: root });
    read = (f) => {
      try {
        return readFileSync(join(root, f), 'utf8');
      } catch {
        return undefined;
      }
    };
  } else {
    files = git('ls-tree', '-r', '--name-only', ref, '--', 'ports/fw')
      .stdout.split('\n')
      .filter((f) => f.endsWith('.toml'));
    read = (f) => fileAtRef(root, ref, f);
  }
  const declarations = files.toSorted().map((file) => ({ file, text: read(file) }));
  const args = ['grep', '-a', '-o', '-n', ...(ref === undefined ? ['--untracked'] : []), '-E', TOKEN_PATTERN];
  if (ref !== undefined) args.push(ref);
  const done = git(...args, '--', '.', ...EXCLUDE);
  if (done.status !== 0 && done.status !== 1) throw new Error(`git grep failed: ${done.stderr.trim()}`);
  const prefix = ref === undefined ? '' : `${ref}:`;
  const hits = [];
  for (const line of done.stdout.split('\n')) {
    if (!line) continue;
    const path = line.slice(prefix.length);
    const a = path.indexOf(':');
    const b = path.indexOf(':', a + 1);
    hits.push({ file: path.slice(0, a), token: path.slice(b + 1) });
  }
  // the core objects, read from the store and named by the path of their sidecar's object
  const { tracking, objects, fetchStore } = storeObjects(git, root, ref);
  if (objects.length) {
    const byStore = new Map(objects.map((o) => [o.spec, o.repoPath]));
    // an object missing from the store has no text to read: that is an error, never "no users"
    const missingOf = () => {
      const present = new Set(
        git('ls-tree', '-r', '--name-only', tracking, '--', ...byStore.keys()).stdout.split('\n'),
      );
      return [...byStore].filter(([spec]) => !present.has(spec)).map(([, repoPath]) => repoPath);
    };
    // a stale tracking ref lacks newer objects: fetch once and recheck before failing
    let missing = missingOf();
    if (missing.length && fetchStore()) missing = missingOf();
    // An object the store does not hold yet is a local build (CI publishes it when the sidecar merges): the working tree's file stands.
    const local = ref === undefined ? missing.filter((repoPath) => existsSync(join(root, repoPath))) : [];
    missing = missing.filter((repoPath) => !local.includes(repoPath));
    if (missing.length) throw new Error(`objects missing from the store (${tracking}): ${missing.join(', ')}`);
    for (const [spec, repoPath] of byStore) if (local.includes(repoPath)) byStore.delete(spec);
    const scan = (args, strip) => {
      const grep = git('grep', '-a', '-o', '-n', ...args);
      if (grep.status !== 0 && grep.status !== 1) throw new Error(`git grep (objects) failed: ${grep.stderr.trim()}`);
      return grep.stdout
        .split('\n')
        .filter(Boolean)
        .map((line) => {
          const path = line.slice(strip);
          const a = path.indexOf(':');
          const b = path.indexOf(':', a + 1);
          return { file: path.slice(0, a), token: path.slice(b + 1) };
        });
    };
    if (byStore.size)
      for (const { file, token } of scan(
        ['-E', TOKEN_PATTERN, tracking, '--', ...byStore.keys()],
        tracking.length + 1,
      )) {
        const repoPath = byStore.get(file);
        if (repoPath) hits.push({ file: repoPath, token });
      }
    if (local.length) hits.push(...scan(['--no-index', '-E', TOKEN_PATTERN, '--', ...local], 0));
  }
  return { declarations, hits, generated: generatedOf(read(GENERATED_FILE)) };
};

// ports/fw declaration file -> the project that generates its entries, read at the ref that is indexed.
const GENERATED_FILE = 'tools/nx/port-uses.generated.json';
const generatedOf = (text) => (text === undefined ? {} : JSON.parse(text));

/** The index (port-uses.mjs `buildIndex`) of the checkout at `ref`; `source`: the result of usesSource when already read. */
export const indexAt = (root, ref, projects, source = usesSource(root, ref)) =>
  buildIndex({
    decls: declarations(source.declarations, source.generated),
    hits: source.hits,
    ownerOf: (file) => ownerOf(file, projects)?.name,
  });
