// The pre-push hook (lefthook.yml): publishes the core objects that the pushed commits' sidecars name to the objects store
// (docs/LAYOUT.md "The objects store"). git gives the pushed refs on stdin; the sidecars (`**/build/*.dko.prov.json`) changed in the
// commits not yet on the remote decide which objects the push needs. `objectsForPush` is the decision, the rest is I/O.
import { execFileSync, spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { basename, dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const SIDECAR = /(^|\/)build\/[^/]+\.dko\.prov\.json$/;
const ZERO = /^0+$/;

/** The objects a push needs: one entry per changed sidecar that still exists, keyed by its source hash. */
export function objectsForPush(changedFiles, readHash, exists) {
  const sidecars = [...new Set(changedFiles)].filter((f) => SIDECAR.test(f) && exists(f)).sort();
  return sidecars.map((sidecar) => ({
    sidecar,
    object: sidecar.replace('.dko.prov.json', '.dko.json'),
    hash: readHash(sidecar),
  }));
}

/** The commits of the pushed refs that the remote lacks: `new..local`, or all not on any remote ref for a new branch. */
export function pushRanges(stdin) {
  return stdin
    .split('\n')
    .map((l) => l.trim().split(/\s+/))
    .filter(([, local]) => local && !ZERO.test(local))
    .map(([, local, , remote]) =>
      remote && !ZERO.test(remote) ? [`${remote}..${local}`] : [local, '--not', '--remotes'],
    );
}

function main() {
  const root = execFileSync('git', ['rev-parse', '--show-toplevel'], { encoding: 'utf8' }).trim();
  const git = (...args) => execFileSync('git', args, { cwd: root, encoding: 'utf8', maxBuffer: 1 << 28 });
  const remote = process.argv[2] ?? process.env.DIGI_OBJECT_REMOTE ?? 'origin';
  const stdin = readFileSync(0, 'utf8');
  const changed = pushRanges(stdin).flatMap((range) =>
    git('log', '--name-only', '--format=', '--diff-filter=AM', ...range, '--', ':(glob)**/build/*.dko.prov.json').split(
      '\n',
    ),
  );
  const objects = objectsForPush(
    changed.filter(Boolean),
    (f) => JSON.parse(readFileSync(join(root, f), 'utf8')).source_sha256,
    (f) => existsSync(join(root, f)),
  );
  if (!objects.length) return;

  const absent = objects.filter(({ object }) => !existsSync(join(root, object)));
  if (absent.length) {
    // An object another developer published and this checkout never built is on the store already.
    let held = new Set();
    try {
      execFileSync('git', ['fetch', '--quiet', remote, `+objects:refs/remotes/${remote}/objects`], {
        cwd: root,
        stdio: 'pipe',
      });
      held = new Set(git('ls-tree', '-r', '--name-only', `refs/remotes/${remote}/objects`).split('\n'));
    } catch {}
    const missing = absent.filter(({ hash, object }) => !held.has(`objects/${hash}/${basename(object)}`));
    if (missing.length) {
      console.error('pre-push: the objects of these changed sidecars are not built here and not in the objects store:');
      for (const { object, hash } of missing) console.error(`  ${object} (source ${hash})`);
      console.error(
        'Build them, then push again: dist/patchkit/patchkit --root . build --tree runtime (and --tree services).',
      );
      process.exit(1);
    }
  }
  const files = objects.filter(({ object }) => existsSync(join(root, object))).map(({ object }) => object);
  if (!files.length) return;
  const patchkit = join(root, 'dist/patchkit/patchkit');
  if (!existsSync(patchkit)) {
    console.error(
      `pre-push: ${files.length} object(s) to publish but dist/patchkit/patchkit is missing: pnpm nx run patchkit:cli`,
    );
    process.exit(1);
  }
  const push = process.env.DIGI_PUSH_OBJECTS_DRY ? [] : ['--push'];
  const r = spawnSync(patchkit, ['--root', root, 'objects', 'publish', ...push, '--remote', remote, ...files], {
    stdio: 'inherit',
  });
  process.exit(r.status ?? 1);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main();
