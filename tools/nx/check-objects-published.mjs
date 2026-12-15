// Every committed provenance sidecar (`**/build/*.dko.prov.json`) names an object (`source_sha256`) that must be in the objects store,
// the `objects` branch of the remote (docs/LAYOUT.md "The objects store"). The objects are not committed, so a sidecar whose object was
// never published leaves a checkout with nothing to read. CI is the only publisher: on a pull request the objects cannot be there yet, so
// CI lists them; after the publish on main, and in the Pages build, they must all be there. No toolchain needed.
//
//   node tools/nx/check-objects-published.mjs                 fail when an object is missing
//   node tools/nx/check-objects-published.mjs --report        list the missing ones, exit 0, and write `missing=N` to $GITHUB_OUTPUT
//   node tools/nx/check-objects-published.mjs --wait SECONDS  fail only when they are still missing after SECONDS (a publish on main
//                                                             is in flight), polling the branch every minute
import { execFileSync } from 'node:child_process';
import { appendFileSync, readFileSync } from 'node:fs';
import { basename, join } from 'node:path';

const root = process.cwd();
const remote = process.env.DIGI_OBJECT_REMOTE ?? 'origin';
const args = process.argv.slice(2);
const report = args.includes('--report');
const waitSeconds = args.includes('--wait') ? Number(args[args.indexOf('--wait') + 1]) : 0;
const git = (...a) => execFileSync('git', a, { cwd: root, encoding: 'utf8', maxBuffer: 1 << 28 });

const sidecars = git('ls-files', '-z', '--', ':(glob)**/build/*.dko.prov.json').split('\0').filter(Boolean);
const wanted = sidecars.map((file) => {
  const hash = JSON.parse(readFileSync(join(root, file), 'utf8')).source_sha256;
  return { file, hash, object: `objects/${hash}/${basename(file).replace('.dko.prov.json', '.dko.json')}` };
});

function missingNow() {
  git('fetch', '--quiet', remote, `+objects:refs/remotes/${remote}/objects`);
  const held = new Set(git('ls-tree', '-r', '--name-only', `refs/remotes/${remote}/objects`).split('\n'));
  return wanted.filter(({ object }) => !held.has(object));
}

let missing = missingNow();
const deadline = Date.now() + waitSeconds * 1000;
while (missing.length && Date.now() < deadline) {
  console.error(`${missing.length} object(s) not published yet, waiting for the publish on main`);
  await new Promise((r) => setTimeout(r, 60_000));
  missing = missingNow();
}

if (report && process.env.GITHUB_OUTPUT) appendFileSync(process.env.GITHUB_OUTPUT, `missing=${missing.length}\n`);
if (missing.length) {
  console.error(
    `${missing.length} of ${sidecars.length} committed object(s) are not in the objects store (branch ${remote}/objects):`,
  );
  for (const { file, hash } of missing) console.error(`  ${file}: source ${hash}`);
  console.error('CI publishes them when the sources merge to main (docs/LAYOUT.md "The objects store").');
  if (!report) process.exit(1);
} else console.log(`objects store: all ${sidecars.length} committed objects are published`);
