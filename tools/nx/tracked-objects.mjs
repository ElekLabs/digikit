// The core DKO inventory used by the core checksum producer and the E8 byte manifest. Objects and their sidecars are not tracked (docs/LAYOUT.md
// "The objects store"): the inventory is what the core module manifests declare as built objects (sources listed), plus the fixtures' tracked
// sidecars. `patchkit build` leaves each object file (and its ignored sidecar) in the tree.
import { execFileSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { dirname, join, normalize, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { read } from './module-manifests.mjs';
import { inObjectsStore } from './store-trees.mjs';

const OBJECT = /\/build\/[^/]+\.dko\.json$/;

export const trackedObjects = (root) => {
  const git = (...args) =>
    execFileSync('git', args, { cwd: root, encoding: 'utf8', maxBuffer: 1 << 28 })
      .split('\0')
      .filter(Boolean);
  const manifestFiles = git(
    'ls-files',
    '-z',
    '--cached',
    '--others',
    '--exclude-standard',
    '--',
    'runtime',
    'services',
  ).filter((f) => f.endsWith('/module.toml'));
  const objects = new Map();
  const add = (path, dir, category) => {
    if (objects.has(path)) throw new Error(`Duplicate tracked object ${path}`);
    objects.set(path, { dir, category });
  };
  for (const file of manifestFiles) {
    const doc = read(root, file);
    if (doc.module.category !== 'core') continue;
    const dir = dirname(file);
    const built = Array.isArray(doc.object) ? doc.object : [];
    for (const o of [...built, doc.system_package, doc.package_part, doc.package_shared].filter(Boolean)) {
      const path = normalize(join(dir, o.path)).split('\\').join('/');
      if (o.sources?.length && OBJECT.test(path)) add(path, dir, 'core');
    }
  }
  // the fixtures keep their sidecars in git: each names an object of its module
  const manifests = new Map();
  for (const sidecar of git('ls-files', '-z', '--cached', '--', ':(glob)**/build/*.dko.prov.json')) {
    const path = sidecar.replace(/\.dko\.prov\.json$/, '.dko.json');
    let dir = dirname(dirname(path));
    while (!manifests.has(dir) && !existsSync(join(root, dir, 'module.toml'))) {
      if (dir === '.') throw new Error(`No module manifest for ${path}`);
      dir = dirname(dir);
    }
    if (!manifests.has(dir)) manifests.set(dir, read(root, join(dir, 'module.toml')).module);
    add(path, dir, manifests.get(dir).category);
  }
  return objects;
};

/** The paths of the tracked objects that the objects store holds (store-trees.mjs): what a reader of the store may ask it for. */
export const storedObjects = (root) => [...trackedObjects(root).keys()].filter(inObjectsStore);

// The manifest invokes this worker under benchlock. Each module gets a separate --out directory
// because independently built modules can use the same relative object filenames.
if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
  const [out, ...dirs] = process.argv.slice(2);
  for (const dir of dirs)
    execFileSync(
      join(root, 'dist/patchkit/patchkit'),
      ['--root', root, 'build', '--force', '--out', join(out, dir), dir],
      {
        cwd: root,
        stdio: ['ignore', 'ignore', 'inherit'],
      },
    );
}
