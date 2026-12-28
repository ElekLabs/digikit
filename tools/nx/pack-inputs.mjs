// Pack reads its explicit manifest library and builds the selected objects, not acceptance graph edges.
import { existsSync, globSync, readFileSync } from 'node:fs';
import { basename, dirname, isAbsolute, join, normalize } from 'node:path';
import { pathDeps } from './cargo.mjs';
import { workspaceMembers } from './cargo-members.mjs';
import { read } from './module-manifests.mjs';
import { BUILD_SOURCES, NOT_BUILD_INPUTS } from './not-build-inputs.mjs';
import { exists, isFile, once, readText } from './graph-build.mjs';

// Headers that a build reads. A textual scan of `#include` and `.include` over the build's sources and the
// headers they reach (conditional includes count: the scan is wider than the preprocessor). A name is looked up in the
// directories of the patchkit include list (cf_include_dirs in packages/patchkit-build/src/build/mod.rs:249 and include_dirs in
// build/sharc.rs:14): the module's build/gen and src directories, then the pinned include directories
// (tools/patchkit/toolchain/pins.toml), and beside the including file. Every directory that holds the name counts.
// A name that no directory holds is not an input. Every header found is an input, whatever its directory.
// Limit: a computed include (`#include MACRO`) is not seen.
const INCLUDE = /^[ \t]*(?:#[ \t]*include|\.include)[ \t]*[<"]([^>"\n]+)[>"]/gm;
const buildHeaders = (workspaceRoot, sources, moduleDirs, privateOnly) => {
  const pins = privateOnly
    ? []
    : Object.values(read(workspaceRoot, 'tools/patchkit/toolchain/pins.toml').include).flat();
  const dirs = [...moduleDirs.flatMap((dir) => [`${dir}/build/gen`, `${dir}/src`]), ...new Set(pins)];
  return sourceIncludeInputs(workspaceRoot, sources, dirs);
};

export const sourceIncludeInputs = (workspaceRoot, sources, dirs) => {
  const seen = new Set();
  const found = new Set();
  const visit = (file) => {
    if (seen.has(file)) return;
    seen.add(file);
    const path = join(workspaceRoot, file);
    const names = once(`sourceIncludeInputs\0${path}`, () =>
      isFile(path) ? [...readFileSync(path, 'utf8').matchAll(INCLUDE)].map(([, name]) => name) : [],
    );
    for (const name of names) {
      for (const dir of new Set([dirname(file), ...dirs])) {
        const candidate = normalize(join(dir, name));
        if (isFile(join(workspaceRoot, candidate))) {
          found.add(candidate);
          visit(candidate);
        }
      }
    }
  };
  for (const source of sources) visit(source);
  return [...found].toSorted().map((file) => `{workspaceRoot}/${file}`);
};

const GLYPH_SET_INPUTS = [
  '{workspaceRoot}/sdk/design/**/*.{mjs,toml}',
  '{workspaceRoot}/packages/dkglyph/{cli,src}/**/*',
];

// As packages/patchkit-build/src/build/glyphs/uses.rs finds it: any C or assembly source of the module's folder, not only of src/.
const INCLUDES_GLYPHS = /^[ \t]*#[ \t]*include[ \t]*[<"]dk_glyphs\.h[>"]/m;
const drawsGlyphs = (workspaceRoot, dir) =>
  once(`drawsGlyphs\0${join(workspaceRoot, dir)}`, () =>
    globSync('**/*.{c,h,s,S}', {
      cwd: join(workspaceRoot, dir),
      exclude: ['build/**', 'tests/**', 'node_modules/**'],
    }).some((file) => INCLUDES_GLYPHS.test(readFileSync(join(workspaceRoot, dir, file), 'utf8'))),
  );

const moduleGlob = (pattern, cwd) => once(`moduleGlob\0${pattern}\0${cwd}`, () => globSync(pattern, { cwd }));

// The merge load selector follows the module's own and explicitly borrowed build inputs. Shared compiler
// surfaces still feed pack and the real conformance run, and are exercised in the gate by the runtime fixtures.
// `own` (a module id) is a pack's target: `patchkit pack` builds only the objects of that module, and only a content module's (a core module's
// objects are read as committed files: packages/patchkit-build/src/build/mod.rs `builds`, module.rs `read_paths`). The other modules of the
// closure then contribute their committed objects and the other files their manifest names, not their sources: the pack of a content module
// succeeds with every source of the required core modules unreadable and gives the same bytes. Without `own` (build-objects, which compiles
// the closure's objects) every closure source is an input.
export const packSourceInputs = (workspaceRoot, byId, manifests, { privateOnly = false, own } = {}) => {
  const bounded = (path) => {
    const normalized = normalize(path);
    if (isAbsolute(normalized) || normalized === '..' || normalized.startsWith('../'))
      throw new Error(`Pack source is outside the workspace: ${path}`);
    return normalized;
  };
  const owners = [...byId].map(([name, module]) => ({ name, root: dirname(module.file) }));
  const cargo = join(workspaceRoot, 'Cargo.toml');
  if (existsSync(cargo))
    for (const root of workspaceMembers(workspaceRoot)) {
      if (isAbsolute(root) || bounded(root) !== root || /[?*[]/.test(root))
        throw new Error(`Ambiguous Cargo workspace member ${root}`);
      owners.push({ name: read(workspaceRoot, join(root, 'Cargo.toml')).package.name, root });
    }
  // A module whose sources the pack compiles: all of the closure, or with `own` that content module alone.
  const compiled = (id, module) =>
    manifests.includes(module.file) && (own === undefined || (id === own && module.manifest?.category !== 'core'));
  const projects = new Set([...byId].filter(([id, module]) => compiled(id, module)).map(([id]) => id));
  const paths = new Set();
  const include = (path, directory = false) => {
    path = bounded(path);
    // Cargo directories retain project ownership, including non-workspace path crates.
    if (directory)
      for (let root = path; root !== '.'; root = dirname(root)) {
        const file = join(workspaceRoot, root, 'project.json');
        if (exists(file)) {
          const project = JSON.parse(readText(file));
          if (project.name) owners.push({ name: project.name, root });
          break;
        }
      }
    // A project nested below a crate directory keeps its own files out of the parent's: it joins the inputs (runtime/core/src/rs/src/package).
    if (directory)
      for (const name of once(`include\0${join(workspaceRoot, path)}`, () =>
        globSync('**/project.json', {
          cwd: join(workspaceRoot, path),
          exclude: (entry) => ['node_modules', 'target'].includes(basename(entry)),
        }).map((nested) => JSON.parse(readFileSync(join(workspaceRoot, path, nested), 'utf8')).name),
      ))
        if (name) projects.add(name);
    const candidates = owners.filter((owner) => path === owner.root || path.startsWith(`${owner.root}/`));
    candidates.sort((a, b) => b.root.length - a.root.length);
    const owner = candidates[0];
    if (owner && candidates.some((other) => other.root === owner.root && other.name !== owner.name))
      throw new Error(`Ambiguous pack source owner: ${path}`);
    if (owner && (!privateOnly || directory)) projects.add(owner.name);
    else {
      paths.add(`{workspaceRoot}/${path}${directory ? '/**/*' : ''}`);
      // Borrowed C/C++ sources read private headers beside them, including computed includes.
      // In a private selection the borrowing module does not get the source owner's other inputs.
      if (!directory && !projects.has(owner?.name) && /\.(?:c|cc|cpp|cxx)$/.test(path))
        paths.add(`{workspaceRoot}/${dirname(path)}/**/*.{h,hh,hpp,hxx}`);
    }
  };
  const crates = new Set();
  const includeCrate = (root) => {
    root = bounded(root);
    if (crates.has(root)) return;
    crates.add(root);
    include(root, true);
    const doc = read(workspaceRoot, join(root, 'Cargo.toml'));
    for (const table of [doc, ...Object.values(doc.target ?? {})])
      for (const kind of ['dependencies', 'dev-dependencies', 'build-dependencies'])
        for (const dependency of Object.values(table[kind] ?? {})) {
          if (dependency?.workspace) throw new Error(`Pack Cargo dependency inherits workspace configuration: ${root}`);
          if (dependency?.path && isAbsolute(dependency.path))
            throw new Error(`Pack Cargo dependency is outside the workspace: ${dependency.path}`);
        }
    // an object is built from the normal and build dependencies: a dev-dependency (test code) is no input
    for (const dependency of pathDeps(workspaceRoot, root, ['dependencies', 'build-dependencies']))
      includeCrate(dependency);
  };
  const buildSources = new Set();
  const buildDirs = new Set();
  // The files of a module that is not compiled: its committed objects and the files its manifest names besides object sources.
  const referenced = (module) => {
    const dir = dirname(module.file);
    const sources = new Set((module.objects ?? []).flatMap((o) => o.sources ?? []));
    const found = new Set((module.objects ?? []).map((o) => o.path));
    const walk = (value) => {
      if (typeof value === 'string') found.add(value);
      else if (Array.isArray(value)) value.forEach(walk);
      else if (value && typeof value === 'object') Object.values(value).forEach(walk);
    };
    walk(module.doc);
    return [...found].filter((rel) => {
      if (!rel || isAbsolute(rel) || /[?*[]|^\.\.|\s/.test(rel) || sources.has(rel)) return false;
      // A built object counts whether or not it is built yet: a fresh checkout and one that has built must have the same key.
      if (rel.endsWith('.dko.json')) return true;
      return isFile(join(workspaceRoot, dir, rel));
    });
  };
  for (const [id, module] of byId) {
    if (!manifests.includes(module.file)) continue;
    if (!compiled(id, module)) {
      for (const rel of referenced(module)) paths.add(`{workspaceRoot}/${bounded(join(dirname(module.file), rel))}`);
      continue;
    }
    buildDirs.add(dirname(module.file));
    // A module with Workbench queries (`workbench/*.proto`): patchkit compiles them with sdk/proto/dk/options.proto
    // (packages/patchkit-build/src/build/wire/queries.rs `Queries::read`) when it builds and packs the module.
    const protos = moduleGlob('workbench/*.proto', join(workspaceRoot, dirname(module.file)));
    if (protos.length) {
      paths.add(`{workspaceRoot}/${dirname(module.file)}/workbench/*.proto`);
      if (!privateOnly) paths.add('{workspaceRoot}/sdk/proto/**/*');
    }
    // A module with generators (`generators/<name>/`): patchkit makes their wrappers and table from the generator.toml files and compiles each
    // `generate.c` into its wrapper, with `generators/` on the include path (packages/patchkit-build/src/build/mod.rs `cf_include_dirs`).
    if (moduleGlob('generators/*/generator.toml', join(workspaceRoot, dirname(module.file))).length)
      paths.add(`{workspaceRoot}/${dirname(module.file)}/generators/**/*`);
    // A module that includes the generated <dk_glyphs.h>: patchkit renders the default glyph set with packages/dkglyph and hashes the pixels into
    // the object's sources (packages/patchkit-build/src/build/glyphs.rs). The module's own `glyphs/` folder is in its project.
    if (drawsGlyphs(workspaceRoot, dirname(module.file))) for (const input of GLYPH_SET_INPUTS) paths.add(input);
    for (const object of module.objects)
      for (const source of object.sources ?? []) {
        if (isAbsolute(source) || /[?*[]/.test(source)) throw new Error(`Ambiguous pack source path: ${source}`);
        const path = bounded(join(dirname(module.file), source));
        include(path);
        buildSources.add(path);
        if (path.endsWith('/Cargo.toml')) includeCrate(dirname(path));
        // Rust sources are not scanned for includes: a Rust object keeps all SDK headers as inputs
        if (!privateOnly && (path.endsWith('/Cargo.toml') || path.endsWith('.rs')))
          paths.add('{workspaceRoot}/sdk/include/**/*');
        // a content module's C object links the SDK components it uses (patchkit build, sdk_lib): all of sdk/src is an input
        if (!privateOnly && path.endsWith('.c') && module.manifest?.category !== 'core') {
          paths.add('{workspaceRoot}/sdk/src/**/*');
          const sdkSources = once(`packSourceInputs\0sdk/src\0${workspaceRoot}`, () =>
            globSync('sdk/src/**/*', { cwd: workspaceRoot }),
          );
          for (const file of sdkSources) buildSources.add(file);
        }
      }
  }
  return [
    { input: BUILD_SOURCES, projects: [...projects].toSorted() },
    ...[...paths].toSorted(),
    ...buildHeaders(workspaceRoot, buildSources, [...buildDirs].toSorted(), privateOnly),
    // No build reads a test source, Markdown or project file (an edit of one re-keys no pack, object build or conformance task).
    ...NOT_BUILD_INPUTS,
  ];
};
