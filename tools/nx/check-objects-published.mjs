// Main publishes, for every commit, one index of the core objects of that commit (`objects/index/<commit>.json` on the `objects` branch of the
// remote, docs/LAYOUT.md "The objects store"): the sidecars are not committed, so the index is what names each object. It is built after the
// merge by the `objects-publish` job, or copied from the nearest index that still stands by the `objects-index` job. This check says that the
// index of HEAD is there and that every object it names is in the store. No toolchain needed.
//
//   node tools/nx/check-objects-published.mjs                 fail when the index of HEAD, or an object it names, is missing
//   node tools/nx/check-objects-published.mjs --wait SECONDS  fail only when they are still missing after SECONDS (the publish on main
//                                                             is in flight), polling the branch every minute
import { execFileSync } from 'node:child_process';

const root = process.cwd();
const remote = process.env.DIGI_OBJECT_REMOTE ?? 'origin';
const args = process.argv.slice(2);
const waitSeconds = args.includes('--wait') ? Number(args[args.indexOf('--wait') + 1]) : 0;
const git = (...a) => execFileSync('git', a, { cwd: root, encoding: 'utf8', maxBuffer: 1 << 28 });
const head = git('rev-parse', 'HEAD').trim();

/** What is missing now: `{ index: true }` when the index of HEAD is not published, else the objects the index names that the store lacks. */
function missingNow() {
  git('fetch', '--quiet', remote, `+objects:refs/remotes/${remote}/objects`);
  const ref = `refs/remotes/${remote}/objects`;
  const held = new Set(git('ls-tree', '-r', '--name-only', ref).split('\n'));
  const path = `objects/index/${head}.json`;
  if (!held.has(path)) return { index: true, objects: [] };
  const index = JSON.parse(git('show', `${ref}:${path}`));
  const objects = Object.entries(index.objects)
    .map(([file, { source_sha256: hash }]) => ({ file, hash, object: `objects/${hash}/${file.split('/').pop()}` }))
    .filter(({ object }) => !held.has(object));
  return { index: false, objects, total: Object.keys(index.objects).length };
}

let missing = missingNow();
const deadline = Date.now() + waitSeconds * 1000;
const isMissing = () => missing.index || missing.objects.length > 0;
while (isMissing() && Date.now() < deadline) {
  console.error(
    missing.index
      ? `the objects index of ${head} is not published yet, waiting for the publish on main`
      : `${missing.objects.length} object(s) not published yet, waiting for the publish on main`,
  );
  await new Promise((r) => setTimeout(r, 60_000));
  missing = missingNow();
}

if (missing.index) {
  console.error(`the objects index of ${head} is not on the objects store (branch ${remote}/objects/objects/index).`);
  console.error('CI publishes it when the commit is on main (docs/LAYOUT.md "The objects store").');
  process.exit(1);
}
if (missing.objects.length) {
  console.error(
    `${missing.objects.length} of ${missing.total} object(s) of the index of ${head} are not in the objects store:`,
  );
  for (const { file, hash } of missing.objects) console.error(`  ${file}: source ${hash}`);
  process.exit(1);
}
console.log(`objects store: the index of ${head} and all ${missing.total} objects it names are published`);
