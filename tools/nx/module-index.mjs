// What the module plugins (modules.mjs: build and pack targets; plugins/device-targets.mjs: device and conformance targets) both read from the
// workspace: the module manifests by id, the core modules with a built object, the patch-set images that hold each module, the modules that
// get a pack target, and the test-only projects. One owner of these sets, so the two plugins cannot disagree about them.
import { globSync, readFileSync } from 'node:fs';
import { dirname, join, matchesGlob } from 'node:path';
import { read, isUploadable } from './module-manifests.mjs';

/** The files of `matched` (a createNodesV2 file list) that are module manifests. Plugin fixtures under sdk/templates are no modules. */
export const manifestFiles = (matched) =>
  matched.filter((f) => f.endsWith('/module.toml') && !f.startsWith('sdk/templates/'));

/** The project.json files of `matched`, parsed: `[file, config]`. */
export const projectFilesOf = (workspaceRoot, matched) =>
  matched
    .filter((f) => f.endsWith('/project.json'))
    .map((f) => [f, JSON.parse(readFileSync(join(workspaceRoot, f), 'utf8'))]);

/** The test-only projects (tag `test-only`): `[file, config]`. */
export const testOnlyOwners = (projectFiles) => projectFiles.filter(([, p]) => p.tags?.includes('test-only'));

/** id -> `{ file, manifest, objects, doc }` of every module manifest in `files`. */
export const manifestsById = (workspaceRoot, files) => {
  const byId = new Map();
  for (const file of files) {
    const doc = read(workspaceRoot, file);
    const { module: manifest, object: objects = [] } = doc;
    const previous = byId.get(manifest.id);
    if (previous) throw new Error(`Duplicate module ${manifest.id} in ${previous.file} and ${file}`);
    byId.set(manifest.id, { file, manifest, objects, doc });
  }
  return byId;
};

/** The core modules: their manifest files (sorted), and the ids of those with a built object. */
export const coreModules = (byId) => ({
  coreManifests: [...byId.values()]
    .filter(({ manifest }) => manifest.category === 'core')
    .map(({ file }) => file)
    .toSorted(),
  coreBuilds: new Set(
    [...byId]
      .filter(
        ([, { manifest, objects, doc }]) =>
          manifest.category === 'core' &&
          [...objects, doc.package_part, doc.package_shared].some((o) => o?.sources?.length),
      )
      .map(([id]) => id),
  ),
});

/**
 * id -> Set of device shorts whose patch-set images hold the module. Patch image composition follows module.requires, not
 * acceptance-fixture graph edges. The patch sets of the device profiles; arbitrary overrides need separate input review.
 */
export const imageModulesOf = (workspaceRoot, byId) => {
  const imageModules = new Map();
  const includeImageModule = (id, device) => {
    const manifest = byId.get(id)?.manifest;
    if (!manifest) throw new Error(`Unknown acceptance patch-set module ${id}`);
    if (imageModules.get(id)?.has(device)) return;
    if (!imageModules.has(id)) imageModules.set(id, new Set());
    imageModules.get(id).add(device);
    for (const required of manifest.requires ?? []) includeImageModule(required, device);
  };
  for (const profile of globSync('devices/*.toml', { cwd: workspaceRoot }).toSorted()) {
    const doc = read(workspaceRoot, profile);
    const sets = doc.patch_sets ?? {};
    // every set: the device tests hold the objects of each one (as outputs of `build-objects`), so they are built first
    for (const ids of Object.values(sets)) for (const id of ids) includeImageModule(id, doc.device?.short ?? profile);
  }
  return imageModules;
};

/**
 * The ids of the modules that get a `pack` target: the modules the gate packs (not patched-in core modules or static fixtures with several
 * ColdFire objects and no dkm_ symbols), the modules and alias sources of the records, the modules a project's target depends on as `<id>:pack`, and
 * `declaring`: the modules with a table, whose packed files the contract cases read.
 */
export const packableModules = (byId, projectFiles, declaring = []) => {
  const uploadable = [...byId].filter(([, { manifest }]) => isUploadable(manifest)).map(([id]) => id);
  const packable = new Set([...uploadable, ...declaring]);
  for (const [, project] of projectFiles) {
    const recs = project.metadata?.runtimeAcceptance ?? [];
    for (const rec of recs) {
      for (const id of rec.modules ?? []) packable.add(id);
      for (const source of Object.values(rec.aliases ?? {})) packable.add(source);
    }
    // A project that depends on `<module>:pack` (the runtime's assembly tests) needs the target to exist:
    // Nx skips a dependency on a missing target without a message.
    for (const target of Object.values(project.targets ?? {})) {
      for (const dep of target.dependsOn ?? []) {
        // Nx accepts 'id:pack', { target: 'id:pack' } and { projects: 'id' | ['id'], target: 'pack' }.
        const entry = typeof dep === 'string' ? { target: dep } : (dep ?? {});
        const named = typeof entry.target === 'string' ? entry.target : '';
        const owners = [].concat(entry.projects ?? []);
        const m = /^(.+):pack$/.exec(named);
        const ids = m ? [m[1]] : named === 'pack' ? owners : [];
        // a pattern (`core/services/*`) names every module whose id matches: a new service needs no line in the project
        for (const id of ids)
          for (const have of byId.keys())
            if (have === id || (id.includes('*') && matchesGlob(have, id))) packable.add(have);
      }
    }
  }
  return packable;
};

/**
 * The test files of the module at `root` (relative to the module): `tests/**\/*.test.ts` without the manual device tests and without
 * the files a nested test-only project owns.
 */
export const moduleTestFiles = (workspaceRoot, root, testOwners) =>
  globSync('tests/**/*.test.ts', { cwd: join(workspaceRoot, root) }).filter(
    (t) =>
      !t.endsWith('.manual.device.test.ts') && !testOwners.some(([pf]) => join(root, t).startsWith(dirname(pf) + '/')),
  );
