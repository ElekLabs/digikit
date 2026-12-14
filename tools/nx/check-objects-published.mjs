// Every committed provenance sidecar (`**/build/*.dko.prov.json`) names an object (`source_sha256`) that must be in the objects store,
// the `objects` branch of the remote (docs/LAYOUT.md "The objects store"). The objects are not committed, so a sidecar whose object was
// never published leaves a checkout with nothing to read. Run by CI on pull requests; no toolchain needed.
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { basename, join } from 'node:path';

const root = process.cwd();
const remote = process.env.DIGI_OBJECT_REMOTE ?? 'origin';
const git = (...args) => execFileSync('git', args, { cwd: root, encoding: 'utf8', maxBuffer: 1 << 28 });

const sidecars = git('ls-files', '-z', '--', ':(glob)**/build/*.dko.prov.json').split('\0').filter(Boolean);
git('fetch', '--quiet', remote, `+objects:refs/remotes/${remote}/objects`);
const held = new Set(git('ls-tree', '-r', '--name-only', `refs/remotes/${remote}/objects`).split('\n'));

const missing = sidecars
  .map((file) => ({ file, hash: JSON.parse(readFileSync(join(root, file), 'utf8')).source_sha256 }))
  .map(({ file, hash }) => ({
    file,
    hash,
    object: `objects/${hash}/${basename(file).replace('.dko.prov.json', '.dko.json')}`,
  }))
  .filter(({ object }) => !held.has(object));

if (missing.length) {
  console.error(
    `${missing.length} of ${sidecars.length} committed object(s) are not in the objects store (branch ${remote}/objects):`,
  );
  for (const { file, hash } of missing) console.error(`  ${file}: source ${hash}`);
  console.error('Publish them from the checkout that built them: mise run objects:publish');
  process.exit(1);
}
console.log(`objects store: all ${sidecars.length} committed objects are published`);
