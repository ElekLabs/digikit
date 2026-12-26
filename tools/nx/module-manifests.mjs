// Shared module manifest and acceptance metadata helpers.
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { galleryGaps as rigGalleryGaps, hasGallery } from '../../packages/sharc-rig-kit/src/gallery-gaps.mjs';
import { read } from './toml.mjs';

export { read };
// The devices a module packs for: those of its ports; no ports means both stock-image devices.
export const packDevices = (m) => {
  if (!m.ports?.length) return ['dt2', 'dn2'];
  return [...new Set(m.ports.map((p) => p.split('-')[0]))];
};
// Every tracked module.toml (templates excluded) with its directory.
const moduleFiles = (root) =>
  execFileSync('git', ['ls-files', '**/module.toml'], { cwd: root, encoding: 'utf8' })
    .split('\n')
    .filter((f) => f && !f.startsWith('sdk/templates/'))
    .map((file) => ({ file, root: dirname(file) }));
// The `[module]` table of every tracked module.toml by id, with its directory (templates excluded).
export const moduleManifests = (root) =>
  new Map(
    moduleFiles(root).map(({ file, root: dir }) => {
      const manifest = read(root, file).module;
      return [manifest.id, { root: dir, manifest }];
    }),
  );
// The files that `Library::read_paths` (packages/patchkit-module/src/module.rs) opens besides module.toml and the committed objects, as repository paths: the
// payload bodies (`[[object]]` with `payload`), the `index_table` of each `[[registry]]`, the committed id list of its declaration tables and the `[system_package]` object. Derived from the manifests,
// so a new module or one more such field needs no hand edit here.
const ID_LIST = 'build/gen/declared_ids.txt';
export const loaderFiles = (root) => {
  const files = new Set();
  for (const { root: dir, file } of moduleFiles(root)) {
    const m = read(root, file);
    const add = (path) => path && files.add(join(dir, path));
    for (const o of m.object ?? []) if (o.payload) add(o.path);
    for (const r of m.registry ?? []) add(r.index_table);
    add(m.system_package?.path);
    if (existsSync(join(root, dir, ID_LIST))) add(ID_LIST);
  }
  return [...files].toSorted();
};
// The ids of the modules whose committed id list has a line of `kind` (`effect`, `machine`): the modules with a table of that kind. The host contract cases find
// them by the same convention (`dkrt_test_support::declared_modules`), so their packs are made before the cases run.
export const modulesDeclaring = (root, kind) =>
  moduleFiles(root)
    .filter(({ root: dir }) => {
      const list = join(root, dir, ID_LIST);
      return (
        existsSync(list) &&
        readFileSync(list, 'utf8')
          .split('\n')
          .some((l) => l.startsWith(`${kind} `))
      );
    })
    .map(({ file }) => read(root, file).module.id)
    .toSorted();
// Whether module `id` has a pack for `dev` (packs follow the module's ports).
export const packsFor = (manifests, id, dev) =>
  !!manifests.get(id) && packDevices(manifests.get(id).manifest).includes(dev);
// Shipped module that is loaded at run time: it gets test-conformance.
export const isFixture = (m) => m.category === 'test';
export const isUploadable = (m) =>
  !isFixture(m) && !!(m.dynamic || m.host || m.type === 'tool' || m.type === 'lfo-shape');
const leaf = (id) => id.split('/').at(-1);
export const dkm = (dev, id) => `dist/modules/${dev}/${leaf(id)}.dkm`;
// The module's address map (docs/ADDRMAP.md), written by `patchkit pack --addrmap` next to the .dkm.
export const dkmMap = (dev, id) => dkm(dev, id).replace(/\.dkm$/, '.addrmap.json');
// Pack output of a module, given its parsed [module] table: a service packs to .dks, every other module to .dkm.
export const packOut = (dev, manifest, id = manifest.id) =>
  manifest.role === 'service' ? dkm(dev, id).replace(/\.dkm$/, '.dks') : dkm(dev, id);
/** The services that the packed file needs (`patchkit services`, one JSON line each), written beside it by the pack target. */
export const servicesOut = (dev, manifest, id = manifest.id) =>
  packOut(dev, manifest, id).replace(/\.dk[ms]$/, '.services.json');
export const packMap = (dev, manifest) => packOut(dev, manifest).replace(/\.dk[ms]$/, '.addrmap.json');
/** The compiler's readable names for the entries of the map, beside it (only a module with a Rust object has them; no key holds it). */
export const packMapNames = (dev, manifest) =>
  packMap(dev, manifest).replace(/\.addrmap\.json$/, '.addrmap.names.json');
export const records = (root) => {
  const file = join(root, 'project.json');
  return existsSync(file) ? (JSON.parse(readFileSync(file, 'utf8')).metadata?.runtimeAcceptance ?? []) : [];
};
// The authored `implicitDependencies` of the project at `root` (its modules under test).
export const modulesUnderTestOf = (root) => {
  const file = join(root, 'project.json');
  return existsSync(file) ? (JSON.parse(readFileSync(file, 'utf8')).implicitDependencies ?? []) : [];
};

// Explicit patchkit libraries include only selected modules and their declared requirements.
export const manifestClosure = (byId, ids) => {
  const files = new Set();
  const visit = (id) => {
    const module = byId.get(id);
    if (!module) throw new Error(`Unknown scoped module ${id}`);
    if (files.has(module.file)) return;
    files.add(module.file);
    for (const required of module.manifest.requires ?? []) visit(required);
  };
  for (const id of ids) visit(id);
  return [...files].toSorted();
};
export const manifestArgs = (files) => files.map((file) => `--manifest ${file}`).join(' ');

// Gaps between a module's manifest and its generated gallery (build/gen/gallery.json): a device of [targets], [module] ports or an
// object's `devices` that a machine does not list, or lists with no parameter (unless `[uses.DEVICE] "machines.param_rows" = 0` declares none), has no knob slots there. `module:check` writes the
// gallery, so a gap is fixed by running it again. Returns one message per gap; a module without machines or gallery has none.
// The gallery rule is the rig kit's (packages/sharc-rig-kit/src/gallery-gaps.mjs); this reads the file of a module directory.
export const galleryGaps = (root, manifest) => {
  const file = join(root, 'build/gen/gallery.json');
  if (!hasGallery(manifest) || !existsSync(file)) return [];
  return rigGalleryGaps(manifest, JSON.parse(readFileSync(file, 'utf8')), file);
};
