// The pre-push hook (lefthook.yml): publishes the core objects that the pushed commits' sidecars name to the objects store
// (docs/LAYOUT.md "The objects store"). git gives the pushed refs on stdin; the sidecars (`**/build/*.dko.prov.json`) changed in the
// pushed commits decide which objects the push needs, and each sidecar is read as committed at the pushed tip, never from the working
// tree. The store is the remote named by DIGI_OBJECT_REMOTE (default origin, as packages/patchkit/src/objstore.rs), whichever remote
// the push goes to. `runPush` is the decision; `main` wires it to git and patchkit.
import { execFileSync, spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const SIDECAR = /(^|\/)build\/[^/]+\.dko\.prov\.json$/;
const ZERO = /^0+$/;

/** The pushed refs of git's pre-push stdin, deletions skipped. */
export function pushedRefs(stdin) {
  return stdin
    .split('\n')
    .map((l) => l.trim().split(/\s+/))
    .filter(([, local]) => local && !ZERO.test(local))
    .map(([localRef, local, remoteRef, remote]) => ({ localRef, local, remoteRef, remote: remote ?? '' }));
}

/** The `git log` revision arguments of the commits a push adds: `remote..local` when the remote's commit is known here, else the
 * commits not on the store remote's refs (a new branch, or a force-push over a commit never fetched). */
export function rangeFor({ local, remote }, storeRemote, known) {
  if (remote && !ZERO.test(remote) && known(remote)) return [`${remote}..${local}`];
  return [local, '--not', `--remotes=${storeRemote}`];
}

/** The objects a push needs, from the sidecars as committed at the pushed tips (`[{ sidecar, text }]`): one per distinct sidecar text. */
export function objectsNeeded(committed) {
  const seen = new Map();
  for (const { sidecar, text } of committed) {
    seen.set(`${sidecar}\0${text}`, {
      sidecar,
      text,
      hash: JSON.parse(text).source_sha256,
      name: basename(sidecar).replace('.dko.prov.json', '.dko.json'),
      module: sidecar.replace(/\/build\/.*/, ''),
    });
  }
  return [...seen.values()].sort((a, b) => a.sidecar.localeCompare(b.sidecar));
}

/**
 * Where each object comes from: `sources.cached(hash, name)` and `sources.local(sidecar, text, name)` give a file path or null (the
 * local build counts only when its sidecar on disk equals the committed text). An object with no file is fine when the store holds it
 * (`held`, a Set of `objects/<hash>/<name>`, null when the store could not be read, with `fetchError` saying why); otherwise it is an
 * error line. Returns `{ publish: [{...object, file}], errors: [string] }`.
 */
export function resolveObjects(objects, sources, held, fetchError, storeRemote) {
  const publish = [];
  const absent = [];
  for (const o of objects) {
    const file = sources.cached(o.hash, o.name) ?? sources.local(o.sidecar, o.text, o.name);
    if (file) publish.push({ ...o, file });
    else absent.push(o);
  }
  const missing = absent.filter((o) => !held?.has(`objects/${o.hash}/${o.name}`));
  const errors = missing.length
    ? [
        `pre-push: objects of changed sidecars are not built here and not in the objects store (remote ${storeRemote}):`,
        ...(fetchError ? [`  could not read the objects store: ${fetchError}`] : []),
        ...missing.map(
          (o) =>
            `  object for ${o.module} at ${o.hash} isn't built; run: dist/patchkit/patchkit --root . build --tree runtime (and --tree services)`,
        ),
      ]
    : [];
  return { publish, errors };
}

/** The exit code and note when publishing failed: only a push to the store remote itself fails, any other remote goes on. */
export function onPublishFailure(pushedRemote, storeRemote, count) {
  if (pushedRemote && pushedRemote !== storeRemote) {
    return {
      code: 0,
      note: `pre-push: could not publish ${count} object(s) to the objects store (remote ${storeRemote}); pushing to ${pushedRemote} goes on`,
    };
  }
  return {
    code: 1,
    note: `pre-push: could not publish ${count} object(s) to the objects store (remote ${storeRemote})`,
  };
}

class HookError extends Error {}

function makeGit(root) {
  return (...args) => {
    try {
      return execFileSync('git', args, {
        cwd: root,
        encoding: 'utf8',
        maxBuffer: 1 << 28,
        stdio: ['ignore', 'pipe', 'pipe'],
      });
    } catch (e) {
      const why = String(e.stderr ?? e.message).trim();
      throw new HookError(`git ${args.join(' ')} failed: ${why}`);
    }
  };
}

/** The I/O around the decisions above. Returns the exit code. `publish(files, remote)` returns true on success. */
export function runPush({ root, stdin, pushedRemote, storeRemote, publish, log = console.error }) {
  const git = makeGit(root);
  const known = (sha) => {
    try {
      git('cat-file', '-e', `${sha}^{commit}`);
      return true;
    } catch {
      return false;
    }
  };
  let objects;
  try {
    const committed = [];
    for (const ref of pushedRefs(stdin)) {
      const names = git(
        'log',
        '--name-only',
        '--format=',
        '--diff-filter=AM',
        ...rangeFor(ref, storeRemote, known),
        '--',
        ':(glob)**/build/*.dko.prov.json',
      );
      for (const sidecar of new Set(names.split('\n').filter((f) => SIDECAR.test(f)))) {
        try {
          committed.push({ sidecar, text: git('show', `${ref.local}:${sidecar}`) });
        } catch {
          // not at the pushed tip: deleted or renamed later in the push
        }
      }
    }
    objects = objectsNeeded(committed);
  } catch (e) {
    log(`pre-push: cannot tell which objects this push needs: ${e.message}`);
    return 1;
  }
  if (!objects.length) return 0;

  const sources = {
    cached: (hash, name) => {
      const f = join(root, 'out/cache/objects', hash, name);
      return existsSync(f) ? f : null;
    },
    local: (sidecar, text) => {
      const side = join(root, sidecar);
      const obj = join(root, sidecar.replace('.dko.prov.json', '.dko.json'));
      return existsSync(side) && readFileSync(side, 'utf8') === text && existsSync(obj) ? obj : null;
    },
  };
  let held = null;
  let fetchError = '';
  if (objects.some((o) => !sources.cached(o.hash, o.name) && !sources.local(o.sidecar, o.text, o.name))) {
    // An object another developer published and this checkout never built is on the store already.
    try {
      git('fetch', '--quiet', storeRemote, `+objects:refs/remotes/${storeRemote}/objects`);
      held = new Set(git('ls-tree', '-r', '--name-only', `refs/remotes/${storeRemote}/objects`).split('\n'));
    } catch (e) {
      fetchError = e.message;
    }
  }
  const { publish: toPublish, errors } = resolveObjects(objects, sources, held, fetchError, storeRemote);
  if (errors.length) {
    for (const l of errors) log(l);
    return 1;
  }
  if (!toPublish.length) return 0;

  const stage = mkdtempSync(join(tmpdir(), 'push-objects-'));
  try {
    const files = toPublish.map((o, i) => {
      const dir = join(stage, String(i));
      mkdirSync(dir);
      const file = join(dir, o.name);
      writeFileSync(file, readFileSync(o.file));
      writeFileSync(join(dir, o.name.replace('.dko.json', '.dko.prov.json')), o.text);
      return file;
    });
    if (publish(files, storeRemote)) return 0;
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
  const { code, note } = onPublishFailure(pushedRemote, storeRemote, toPublish.length);
  log(note);
  return code;
}

function main() {
  const root = execFileSync('git', ['rev-parse', '--show-toplevel'], { encoding: 'utf8' }).trim();
  const storeRemote = process.env.DIGI_OBJECT_REMOTE ?? 'origin';
  const publish = (files, remote) => {
    const patchkit = join(root, 'dist/patchkit/patchkit');
    if (!existsSync(patchkit)) {
      console.error(
        `pre-push: ${files.length} object(s) to publish but dist/patchkit/patchkit is missing: pnpm nx run patchkit:cli`,
      );
      return false;
    }
    const push = process.env.DIGI_PUSH_OBJECTS_DRY ? [] : ['--push'];
    return (
      spawnSync(patchkit, ['--root', root, 'objects', 'publish', ...push, '--remote', remote, ...files], {
        stdio: 'inherit',
      }).status === 0
    );
  };
  process.exit(runPush({ root, stdin: readFileSync(0, 'utf8'), pushedRemote: process.argv[2], storeRemote, publish }));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main();
