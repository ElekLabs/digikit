// Cache key and input audit of the coupled PGO `digi-emud` daemon (the Nx `daemon-<dev>` targets) and of the SHARC core library.
//
//   node tools/nx/emud-key.mjs key (--device DEV | < SPEC)
//   node tools/nx/emud-key.mjs spec --device DEV                    prints the SPEC of the daemon build of DEV
//   node tools/nx/emud-key.mjs guest-key --entry DIR --keep SHORT [--core-key KEY]   < SPEC
//   node tools/nx/emud-key.mjs build-key --device DEV [--core-key KEY]   the build key (the guest key's inputs and the PGO profile): only the guard set follows it
//   node tools/nx/emud-key.mjs audit --depfile FILE --target-dir DIR [--daemon] < SPEC
//   node tools/nx/emud-key.mjs nodsp-key --depfile FILE --target-dir DIR --out FILE
//
// SPEC is `{ root?, globs?, drop?, files?, gen?, profdata?, rustc, flags }`. `--device DEV` builds the spec of the daemon of DEV here (`daemonSpec`: the PGO
// profile through tools/devtools/pgo, `rustc -vV`, the build flags); the core library keys are tools/nx/core-key.mjs (it reuses this file's hashing).
// `key` is a sha256 over the source files (SOURCE_GLOBS, content), the recipe scripts (RECIPE_FILES), the PGO profile (content), `rustc -vV` and the flags
// (including the toolchain pin). The daemon holds no generated core (it loads the core library of each device, whose key is in the test key).
// `guest-key` is the key of a device test that does not run patchkit: the files of digi-engine only, without the files of the other devices, plus the RPC
// SCHEMA_VERSION and the SNAPSHOT_FORMAT, with everything of the build except the PGO profile, its flags (`withoutPgo`) and the scripts that only make profiles; `verify_build daemons` writes it to dist/bytes/daemon-test-<device>.key and daemon-guest-<device>.key.
// `audit` reads the dependency file cargo wrote (`digi-emud.d`) and reports what the key does not cover. Files under the cargo target directory (build-script
// OUT_DIR files, the binary) are build outputs and allowed. Registry crates are not listed by cargo; the Cargo.lock slice (`LOCK_SLICE`) covers them. With --daemon it
// also reports the files of the control crate that the engine build read, and the workspace crates of the daemon's closure that SOURCE_GLOBS does not name
// (or names without the daemon linking them): the list is fixed here, because a derivation from `cargo metadata` would hash other files than it always has.
//
// The record format and the hashes are those of the Python tool this replaces: a content-addressed store (dist cache, <git dir>/emud-cache, sharc-core-cache) is keyed by them.
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, readdirSync, readFileSync, realpathSync, statSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parse } from 'smol-toml';
import { sliceOfPackages } from './cargo-lock-slice.mjs';
import { isTestSource } from './test-source.mjs';
import { TOOLCHAIN, TRIPLE } from './rust-env.mjs';
import { PgoWorkspace } from '../devtools/pgo/pgo-workspace.mjs';
import { pythonJson, sha256Text } from '../devtools/pgo/python-json.mjs';
import { useFlags } from '../devtools/pgo/profile-flags.mjs';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');

/** The flag that holds the slice of Cargo.lock and of the root manifest: of the daemon (`digi-control`) in a build key, of the engine in a guest key. */
const LOCK_SLICE = 'cargo-lock-slice';

// The concept crates of packages/patchkit that the daemon links (through digi-engine). The generator, wasm and CLI crates are not in the list:
// an edit of them selects no device test and moves no daemon key.
const PATCHKIT_DAEMON_CRATES = [
  'patchkit-firmware',
  'patchkit-object',
  'patchkit-contract',
  'patchkit-build',
  'patchkit-module',
  'patchkit-apply',
];
// Every crate of the patchkit split (the daemon links six of them): the test key leaves their sources out.
const PATCHKIT_CRATES = [...PATCHKIT_DAEMON_CRATES, 'patchkit-gen', 'patchkit-wasm', 'patchkit'];

// git pathspecs (glob magic) of the repository files cargo reads for digi-emud with sharc,play.
// Cargo.toml and Cargo.lock are not in the list: the key holds their slice for the crates it builds (`LOCK_SLICE`, tools/nx/cargo-lock-slice.mjs).
export const SOURCE_GLOBS = [
  'rust-toolchain',
  'rust-toolchain.toml',
  '.cargo/**',
  'packages/emulator/**',
  'packages/dkaddrmap/**',
  'packages/dkports/**',
  'packages/dkpatchrecord/**',
  'packages/dksharc/**',
  'packages/dkheader/**',
  'packages/module-tables/**',
  'packages/device-model/**',
  'packages/dkdecl/**',
  'packages/dksample/**',
  'packages/dkupload/**',
  ...PATCHKIT_DAEMON_CRATES.map((c) => `packages/${c}/**`),
  'packages/patchkit-src-id/**',
  // patchkit compiles in the test-source patterns (include_str! in src/build/test_source.rs), and this key reads them
  'config/test-source-patterns.json',
  'runtime/core/abi/Cargo.toml',
  'runtime/core/abi/src/**',
  'runtime/core/fit/Cargo.toml',
  'runtime/core/fit/build.rs',
  'runtime/core/fit/src/**',
  'runtime/core/sdk/Cargo.toml',
  'runtime/core/sdk/build.rs',
  'runtime/core/sdk/src/**',
  'devices/**',
  'ports/*-*/**/*.toml',
  'ports/fw/interrupt.toml', // patchkit-firmware's build.rs embeds it
  'tests/scenarios/*.json',
  'sdk/decl/**',
  'sdk/proto/**',
  'runtime/core/abi.toml',
  'tools/patchkit/toolchain/**',
  'tools/sharc_dev/sharc_core/seed_tables.py',
];

// The scripts that decide how the build runs (generated core, profile, flags, plain build).
export const RECIPE_FILES = [
  'tools/nx/emud-key.mjs',
  // the file filter and the toolchain pin this key reads (config/test-source-patterns.json is in SOURCE_GLOBS)
  'tools/nx/test-source.mjs',
  'tools/nx/rust-env.mjs',
  'tools/devtools/verify_build.py',
  'tools/devtools/stablebin.py',
  'tools/devtools/store.py',
  'tools/emulator/digi_env.py',
  'tools/emulator/native_pgo.py',
  'tools/devtools/wb_pgo.py',
  'tools/devtools/pgo/*.mjs',
  'tools/emulator/native_target.py',
  'tools/emulator/native_emu.py',
];

// The scripts that only produce PGO profiles: the one part of RECIPE_FILES the test keys leave out.
const PGO_RECIPE_FILES = ['tools/emulator/native_pgo.py', 'tools/devtools/wb_pgo.py', 'tools/devtools/pgo/*.mjs'];
const GUEST_RECIPE_FILES = RECIPE_FILES.filter((f) => !PGO_RECIPE_FILES.includes(f));

/** The text of build flags without the PGO flags: `-Cprofile-use=` and `-Cprofile-generate=` (with their profile path or directory), the warning switch that
 * goes with a profile, and the `plain` marker of a build with none. Everything else stays. */
export const withoutPgoFlags = (text) =>
  text
    .replace(/-Cprofile-(?:use|generate)=(?:<[^>]*>|\S*)/g, ' ') // the path, or the stand-in `<profdata sha256 ...>` of a key
    .split(/\s+/)
    .filter((t) => t && t !== '-Cllvm-args=-no-pgo-warn-mismatch' && t !== 'plain')
    .join(' ');

/** The inputs of a build without the PGO profile and its flags (the deny-list of the test keys: nothing else is left out). */
export const withoutPgo = (inputs) => ({
  ...inputs,
  profdata: null,
  flags: Object.fromEntries(
    Object.entries(inputs.flags ?? {})
      .filter(([name]) => name !== 'pgo')
      .map(([name, value]) => [name, typeof value === 'string' ? withoutPgoFlags(value) : value]),
  ),
});

const MANIFEST = 'packages/emulator/control/Cargo.toml';
const FEATURES = 'sharc,play';
const NODSP_FEATURES = 'cf-profile';
const BIN = 'digi-emud';
const CONTROL = 'packages/emulator/control/';
const ENGINE_CRATE = 'digi-engine';
/** The Cargo package of the daemon, from its manifest. */
const controlPackage = (root) => parse(readFileSync(join(root, MANIFEST), 'utf8')).package.name;
// The test key leaves out the patchkit sources: a test result follows the patched image bytes (dist/bytes/images.sha256).
const TEST_KEY_EXCLUDED = [...PATCHKIT_CRATES.map((c) => `packages/${c}/`), 'out/'];
// `keep` value: leave no device's files out (the no-DSP daemon serves devices without a cell).
const ALL_DEVICES = '*';
// Where a test directory is a unit-test source: the top-level `tests/` holds fixtures that builds read (tools/nx/not-build-inputs.mjs TEST_ROOTS).
const TEST_ROOT_PREFIXES = ['packages/', 'modules/', 'runtime/', 'services/', 'ports/bindings/'];

const cmp = (a, b) => (a < b ? -1 : a > b ? 1 : 0);
const sha256File = (path) => createHash('sha256').update(readFileSync(path)).digest('hex');

/** json.dumps(sort_keys=True, separators=(',', ':')) of Python (tools/devtools/pgo/python-json.mjs, the one owner of that text). */
export const canonical = (value) => pythonJson(value, { sortKeys: true, compact: true });

/** Whether no build reads the repository file `name`: a unit-test source below a project root, Markdown, an Nx project file or a service surface baseline.
 * The same files tools/nx/not-build-inputs.mjs leaves out of the Nx build inputs, so the Nx task and the store key agree. */
export const isNotBuildInput = (name) =>
  ['.md', '.dko.prov.json', '.dko.names.json', '.dko.origin.json'].some((suffix) => name.endsWith(suffix)) ||
  ['project.json', 'surface.toml'].includes(name.slice(name.lastIndexOf('/') + 1)) ||
  (TEST_ROOT_PREFIXES.some((p) => name.startsWith(p)) && isTestSource(name));

/** Files of the repository (tracked, or untracked and not ignored) that match `globs` (default: SOURCE_GLOBS and RECIPE_FILES), by name. */
export const repoFiles = (root = ROOT, globs = [...SOURCE_GLOBS, ...RECIPE_FILES], list = gitNames) =>
  [...new Set(list(root, globs))].filter((n) => n && !isNotBuildInput(n) && isFile(join(root, n))).toSorted(cmp);

/** The names git lists for `globs` (tracked, or untracked and not ignored); a test passes its own lister to `repoFiles` instead. */
export const gitNames = (root, globs) => {
  const done = spawnSync(
    'git',
    ['ls-files', '-z', '--cached', '--others', '--exclude-standard', '--', ...globs.map((g) => `:(glob)${g}`)],
    { cwd: root, encoding: 'utf8', maxBuffer: 1 << 28 },
  );
  if (done.status !== 0) throw new Error(`git ls-files failed: ${done.stderr}`);
  return done.stdout.split('\0');
};

const isFile = (path) => {
  try {
    return statSync(path).isFile();
  } catch {
    return false;
  }
};
const isDir = (path) => {
  try {
    return statSync(path).isDirectory();
  } catch {
    return false;
  }
};

/** Every file below `folder` (relative posix name -> path). */
export const treeFiles = (folder) => {
  if (!isDir(folder)) throw new Error(`generated core directory ${folder} is missing`);
  return Object.fromEntries(
    readdirSync(folder, { recursive: true })
      .map((n) => n.split(sep).join('/'))
      .filter((n) => isFile(join(folder, n)))
      .map((n) => [n, join(folder, n)]),
  );
};

export const hashed = (entries) =>
  entries.map(([name, path]) => [name, sha256File(path)]).toSorted((a, b) => cmp(a[0], b[0]) || cmp(a[1], b[1]));
export const genRecord = (gen) =>
  Object.fromEntries(Object.entries(gen).map(([label, folder]) => [label, hashed(Object.entries(treeFiles(folder)))]));

/** The inputs of SPEC: `files` (name -> path, from git and the spec's own `files`), the generated core directories, the profile, rustc and the flags. */
export const resolveInputs = (spec, list = gitNames) => {
  const root = spec.root ?? ROOT;
  const drop = new Set(spec.drop ?? []);
  const files = Object.fromEntries(
    repoFiles(root, spec.globs ?? undefined, list)
      .filter((n) => !drop.has(n))
      .map((n) => [n, join(root, n)]),
  );
  Object.assign(files, spec.files ?? {});
  return {
    root,
    files,
    gen: spec.gen ?? {},
    profdata: spec.profdata ?? null,
    rustc: spec.rustc,
    flags: spec.flags ?? {},
  };
};

/** sha256 over the canonical serialisation of the inputs (independent of the order of the files). */
export const keyOf = (inputs) =>
  sha256Text(
    canonical({
      version: 1,
      files: hashed(Object.entries(inputs.files)),
      gen: genRecord(inputs.gen),
      profdata: inputs.profdata ? sha256File(inputs.profdata) : null,
      rustc: inputs.rustc,
      flags: inputs.flags,
    }),
  );

const run = (argv, cwd) => {
  const done = spawnSync(argv[0], argv.slice(1), { cwd, encoding: 'utf8', maxBuffer: 1 << 28 });
  if (done.status !== 0) throw new Error(`${argv.join(' ')} failed: ${done.stderr}`);
  return done.stdout;
};
const cargo = (...args) => ['rustup', 'run', TOOLCHAIN, 'cargo', ...args];

const workspaceGraph = (root, features) => {
  const meta = JSON.parse(
    run(
      cargo(
        'metadata',
        '--format-version',
        '1',
        '--manifest-path',
        MANIFEST,
        '--features',
        features,
        '--offline',
        '--locked',
      ),
      root,
    ),
  );
  const graph = new Map(
    meta.resolve.nodes.map((n) => [
      n.id,
      n.deps.filter((d) => d.dep_kinds.some((k) => k.kind === null || k.kind === 'build')).map((d) => d.pkg),
    ]),
  );
  return { graph, packages: new Map(meta.packages.map((p) => [p.id, p])), manifest: resolve(root, MANIFEST) };
};

const reach = ({ graph, packages }, start, skip = () => false) => {
  const seen = new Set();
  const todo = [start];
  while (todo.length) {
    const node = todo.pop();
    if (seen.has(node) || skip(packages.get(node).name)) continue;
    seen.add(node);
    todo.push(...(graph.get(node) ?? []));
  }
  return seen;
};

/** Repository directories (trailing slash) of the workspace crates among `nodes`. */
const crateDirs = ({ packages }, nodes, root) => {
  const base = realpathSync(root);
  return [...nodes]
    .flatMap((n) => {
      const dir = dirname(packages.get(n).manifest_path);
      const rel = relative(base, dir);
      return rel && !rel.startsWith('..') ? [`${rel.split(sep).join('/')}/`] : [];
    })
    .toSorted(cmp);
};

/** The workspace crates reached only through the patchkit crates (reachable from the daemon crate with them, not without them). */
export const patchkitOnlyDirs = (root = ROOT, features = FEATURES) => {
  const g = workspaceGraph(root, features);
  const start = [...g.packages.values()].find((p) => resolve(p.manifest_path) === g.manifest).id;
  const without = reach(g, start, (name) => PATCHKIT_CRATES.includes(name));
  return crateDirs(
    g,
    [...reach(g, start)].filter((n) => !without.has(n)),
    root,
  );
};

/** The workspace crates the daemon links that digi-engine does not reach: the plumbing (digi-control and whatever only it uses). */
export const nonEngineDirs = (root = ROOT, features = FEATURES) => {
  const g = workspaceGraph(root, features);
  const start = [...g.packages.values()].find((p) => p.name === ENGINE_CRATE).id;
  const engine = reach(g, start);
  return crateDirs(
    g,
    [...g.graph.keys()].filter((n) => !engine.has(n)),
    root,
  );
};

/** The workspace crates of the daemon's closure (repository directories, no trailing slash). */
export const closureCrateDirs = (root = ROOT, features = FEATURES) => {
  const g = workspaceGraph(root, features);
  const start = [...g.packages.values()].find((p) => resolve(p.manifest_path) === g.manifest).id;
  return crateDirs(g, reach(g, start), root).map((d) => d.slice(0, -1));
};

/** The differences between the workspace crate directories `dirs` and the SOURCE_GLOBS `globs` (empty: every crate is keyed, and no listed crate is unused). */
export const crateListProblemsOf = (dirs, globs, root) => {
  const covered = (dir) =>
    globs.some((g) => (g.endsWith('/**') ? `${dir}/`.startsWith(g.slice(0, -2)) : g.startsWith(`${dir}/`)));
  const problems = dirs
    .filter((d) => !covered(d))
    .map((d) => `${d}: a crate of the daemon that SOURCE_GLOBS does not name`);
  for (const g of globs) {
    const dir = g.endsWith('/**') ? g.slice(0, -3) : null;
    if (dir && existsSync(join(root, dir, 'Cargo.toml')) && !dirs.includes(dir))
      problems.push(`${dir}: named by SOURCE_GLOBS, but the daemon does not link it`);
  }
  return problems;
};
const crateListProblems = (root = ROOT) => crateListProblemsOf(closureCrateDirs(root), SOURCE_GLOBS, root);

/** The crates the daemon links, `name vVERSION` per line (workspace paths removed), from `cargo tree` on the pinned toolchain. */
export const cargoClosure = (root = ROOT, features = FEATURES) =>
  [
    ...new Set(
      run(
        cargo(
          'tree',
          '--manifest-path',
          MANIFEST,
          '--features',
          features,
          '--offline',
          '--locked',
          '-e',
          'normal,build',
          '--prefix',
          'none',
          '--no-dedupe',
          '--format',
          '{p}',
        ),
        root,
      )
        .split('\n')
        .map((l) => l.trim().replace(/ \(.*$/, ''))
        .filter(Boolean),
    ),
  ]
    .toSorted(cmp)
    .join('\n');

/** Repository file prefixes of the device files of devices without an acceptance cell: the daemon embeds them (device-profile build.rs) but no test of a
 * device with a cell observes them. With `keep` (a device short id) the prefixes are those of every device except `keep`. Same rule as tools/nx/device-files.mjs. */
export const nonCellDevicePrefixes = (root = ROOT, keep = null) =>
  (existsSync(join(root, 'devices')) ? readdirSync(join(root, 'devices')) : [])
    .filter((f) => f.endsWith('.toml'))
    .toSorted(cmp)
    .flatMap((file) => {
      const t = parse(readFileSync(join(root, 'devices', file), 'utf8'));
      const short = t.device?.short;
      if (!short) return [];
      if (keep === null ? t.acceptance?.firmware : short === keep) return [];
      const stem = basename(file, '.toml');
      return [`devices/${stem}`, `devices/cf-native/${stem}-`, `ports/${short}-`];
    });

/** The daemon part of the cache key of a device test that does not run patchkit itself: the files of `names` without the test-key exclusions. */
const daemonRecord = (inputs, names, closure, root, patchkitOnly, keep, extra, list) => {
  const bare = withoutPgo(inputs);
  const excluded = [
    ...TEST_KEY_EXCLUDED,
    ...patchkitOnly,
    ...(keep === ALL_DEVICES ? [] : nonCellDevicePrefixes(root, keep)),
  ];
  return sha256Text(
    canonical({
      version: 2,
      files: names
        .filter((n) => !excluded.some((p) => n.startsWith(p)) && !isTestSource(n))
        .map((n) => [n, sha256File(join(root, n))])
        .toSorted((a, b) => cmp(a[0], b[0]) || cmp(a[1], b[1])),
      closure,
      gen: genRecord(inputs.gen),
      // Everything the build had except the PGO profile and its flags (`withoutPgo`), and except the scripts that only make profiles.
      recipe: hashed(repoFiles(root, GUEST_RECIPE_FILES, list).map((n) => [n, join(root, n)])),
      rustc: bare.rustc,
      // the guest is the engine: the lock slice of the build key (the daemon's) narrows to the engine's closure
      flags:
        LOCK_SLICE in bare.flags ? { ...bare.flags, [LOCK_SLICE]: sliceOfPackages([ENGINE_CRATE], root) } : bare.flags,
      ...extra,
    }),
  );
};

/** `SCHEMA_VERSION` (proto.rs, the RPC contract) and `SNAPSHOT_FORMAT` (snapshot_store.rs, the snapshot container) of the control crate. */
export const contractVersions = (root = ROOT) =>
  Object.fromEntries(
    [
      ['SCHEMA_VERSION', 'src/proto.rs'],
      ['SNAPSHOT_FORMAT', 'src/snapshot_store.rs'],
    ].map(([name, file]) => {
      const m = new RegExp(`pub const ${name}: u32 = (\\d+);`).exec(readFileSync(join(root, CONTROL, file), 'utf8'));
      if (!m) throw new Error(`emud-key: ${name} not found in control ${file}`);
      return [name, Number(m[1])];
    }),
  );

/** The key of a device test: the daemon record over the engine's files `names` plus the control constants. */
export const guestKeyOf = (
  inputs,
  names,
  closure,
  { root = ROOT, patchkitOnly = [], keep = null, versions = null, list = gitNames } = {},
) =>
  daemonRecord(
    inputs,
    names,
    closure,
    root,
    patchkitOnly,
    keep,
    { kind: 'guest', versions: versions ?? contractVersions(root) },
    list,
  );

/**
 * The build key of the daemon of a device: the whole of its build, PGO profile and flags included, and the key of the core library the build loads
 * (`coreKey`). The guest key holds all of it but the PGO profile and its flags, so a retrain leaves every device test alone and changes this key. Only the
 * guard set of device runs follows it (dist/bytes/daemon-build-<device>.key): a retrain reruns that set, which proves the new binary still boots and plays.
 */
export const buildKeyOf = (inputs, root = ROOT, coreKey = '', list = gitNames) =>
  sha256Text(
    canonical({
      version: 1,
      kind: 'build',
      recipe: hashed(repoFiles(root, RECIPE_FILES, list).map((n) => [n, join(root, n)])),
      profdata: inputs.profdata ? sha256File(inputs.profdata) : null,
      rustc: inputs.rustc,
      flags: inputs.flags,
      core: coreKey,
    }),
  );

/** The dependencies of a make-style .d file (`target: dep dep`, `\ ` escapes a space, `\` + newline continues). */
export const parseDepfile = (text) => {
  const deps = [];
  for (const line of text
    .replaceAll('\\\r\n', ' ')
    .replaceAll('\\\n', ' ')
    .split(/\r\n|\r|\n/)) {
    let cut = -1;
    for (let i = 0; i < line.length; i++) {
      const atSeparator = line[i] === ':' && (i + 1 === line.length || ' \t'.includes(line[i + 1]));
      if (atSeparator && (i === 0 || line[i - 1] !== '\\')) {
        cut = i;
        break;
      }
    }
    if (cut < 0) continue;
    let token = '';
    for (let i = cut + 1; i < line.length; i++) {
      const ch = line[i];
      if (ch === '\\' && i + 1 < line.length && line[i + 1] === ' ') {
        token += ' ';
        i++;
      } else if (ch === ' ' || ch === '\t') {
        if (token) deps.push(token);
        token = '';
      } else token += ch;
    }
    if (token) deps.push(token);
  }
  // rustc on Windows writes verbatim paths (`\\?\C:\...`): the prefix is dropped so that paths compare equal.
  return [...new Set(deps.map((d) => d.replace(/^\\\\\?\\/, '')))];
};

// Path.resolve() of Python (symlinks of the existing part resolved, the rest kept).
export const resolved = (path) => {
  const abs = resolve(path);
  for (let p = abs, tail = ''; ; p = dirname(p)) {
    try {
      return join(realpathSync(p), tail);
    } catch {
      tail = join(basename(p), tail);
      if (dirname(p) === p) return abs;
    }
  }
};
const below = (path, dir) => path === dir || path.startsWith(dir + sep);

/** The files of the repository (names relative to `root`) that the build read: the dependency file entries below `root`, outside the cargo target directory. */
export const repoFilesOfDepfile = (depfileText, root, targetDir) => {
  const out = resolved(targetDir);
  const base = resolved(root);
  return [
    ...new Set(
      parseDepfile(depfileText)
        .map((d) => resolved(d))
        .filter((p) => !below(p, out) && below(p, base) && p !== base && isFile(p))
        .map((p) => relative(base, p).split(sep).join('/')),
    ),
  ].toSorted(cmp);
};

/** The depfile entries that the key does not cover and that are no build output (empty: complete). */
export const audit = (inputs, depfileText, targetDir, root = ROOT) => {
  const covered = new Set(Object.values(inputs.files).map(resolved));
  for (const folder of Object.values(inputs.gen))
    for (const p of Object.values(treeFiles(folder))) covered.add(resolved(p));
  if (inputs.profdata) covered.add(resolved(inputs.profdata));
  const out = resolved(targetDir);
  const base = resolved(root);
  // rustc lists the file of a `#[cfg(test)] mod` in the depfile without compiling it: a test source, Markdown or Nx project file is no build input.
  const leftOut = (path) =>
    path.startsWith(base + sep) &&
    isNotBuildInput(
      path
        .slice(base.length + 1)
        .split(sep)
        .join('/'),
    );
  const missing = [];
  for (const dep of parseDepfile(depfileText)) {
    const path = resolved(dep);
    if (below(path, out) || leftOut(path)) continue;
    if (isDir(path)) {
      // A build script's rerun-if-changed on a directory: every file below it is an input.
      for (const n of readdirSync(path, { recursive: true }).toSorted(cmp)) {
        const f = join(path, n);
        if (isFile(f) && !covered.has(resolved(f)) && !leftOut(resolved(f))) missing.push(f);
      }
    } else if (!covered.has(path)) missing.push(dep);
  }
  return missing;
};

/** The files of the control crate in `names` (the engine's own dependency file; empty: the engine does not read the plumbing). */
export const engineAudit = (names) => names.filter((n) => n.startsWith(CONTROL));

/** The dependency file rustc wrote for the engine library in `targetDir` (the newest `deps/digi_engine-*.d`: the build's own). */
export const engineDepfile = (targetDir) => {
  const folders = [
    join(targetDir, 'release', 'deps'),
    ...(isDir(targetDir) ? readdirSync(targetDir).map((d) => join(targetDir, d, 'release', 'deps')) : []),
  ];
  const found = folders
    .filter(isDir)
    .flatMap((f) =>
      readdirSync(f)
        .filter((n) => /^digi_engine-.*\.d$/.test(n))
        .map((n) => join(f, n)),
    )
    .toSorted((a, b) => statSync(a).mtimeMs - statSync(b).mtimeMs);
  if (!found.length) throw new Error(`no digi_engine dependency file below ${targetDir}`);
  return found.at(-1);
};

/** The guest files among the daemon's repository files `names`: those below no crate that digi-engine does not reach. */
export const engineFiles = (names, root = ROOT, features = FEATURES) => {
  const drop = nonEngineDirs(root, features);
  return names.filter((n) => !drop.some((d) => n.startsWith(d)));
};

/** The key of the no-DSP daemon (Nx `digi-control:daemon-nodsp`) from the dependency file of its build; throws when the engine build read control files. */
export const nodspFlags = () => ({
  manifest: MANIFEST,
  features: NODSP_FEATURES,
  triple: TRIPLE,
  profile: 'release',
  locked: '1',
  bin: BIN,
  toolchain: TOOLCHAIN,
  variant: 'nodsp',
});

export const nodspKey = (depfile, targetDir, root = ROOT) => {
  const names = repoFilesOfDepfile(readFileSync(depfile, 'utf8'), root, targetDir);
  const flags = { ...nodspFlags(), [LOCK_SLICE]: sliceOfPackages([controlPackage(root)], root) };
  const base = { gen: {}, profdata: null, rustc: run(['rustup', 'run', TOOLCHAIN, 'rustc', '-vV'], root), flags };
  const bad = engineAudit(repoFilesOfDepfile(readFileSync(engineDepfile(targetDir), 'utf8'), root, targetDir));
  if (bad.length)
    throw new Error(
      `emud-key: the engine build reads control files (the guest must not depend on the plumbing): ${bad.join(', ')}`,
    );
  return guestKeyOf(base, engineFiles(names, root, NODSP_FEATURES), cargoClosure(root, NODSP_FEATURES), {
    root,
    patchkitOnly: patchkitOnlyDirs(root, NODSP_FEATURES),
    keep: ALL_DEVICES,
  });
};

/**
 * The spec of the daemon build of `device`: the flags that decide how it builds, the PGO profile (the newest of the device, as `wb pgo` resolves it for the
 * daemon's core) and `rustc -vV`. The flag text names the profile by its content (`<profdata sha256 ...>`), so the key is the same in every lane.
 * @param {string} device
 * @param {{ pgo?: PgoWorkspace, env?: Record<string, string | undefined>, root?: string }} [options]
 */
export const daemonSpec = (device, { env = process.env, pgo = PgoWorkspace.forHost({ env }), root = ROOT } = {}) => {
  const flags = {
    device,
    manifest: MANIFEST,
    features: FEATURES,
    triple: pgo.toolchain.triple,
    profile: 'release',
    locked: '1',
    bin: BIN,
    toolchain: TOOLCHAIN,
    [LOCK_SLICE]: sliceOfPackages([controlPackage(root)], root),
    SHARC_REGIONBENCH_SOL: env.SHARC_REGIONBENCH_SOL ?? '',
  };
  const files = env.SHARC_REGIONBENCH_SOL ? { 'env:SHARC_REGIONBENCH_SOL': env.SHARC_REGIONBENCH_SOL } : {};
  const profdata = pgo.resolver.check(device, { gen: pgo.daemonCore(device) }).profile ?? null;
  flags.rustflags = profdata
    ? useFlags(`<profdata sha256 ${sha256File(profdata)}>`, { realpath: (p) => p, standIn: true })
    : 'plain';
  // The developer guide is also excluded from the Nx daemon and gate inputs.
  return {
    drop: ['packages/emulator/README.md'],
    files,
    profdata,
    rustc: run(['rustup', 'run', TOOLCHAIN, 'rustc', '-vV'], root),
    flags,
  };
};

const readSpec = (args) =>
  flag(args, 'device') ? daemonSpec(flag(args, 'device')) : JSON.parse(readFileSync(0, 'utf8'));
const flag = (args, name) => {
  const at = args.indexOf(`--${name}`);
  return at < 0 ? undefined : args[at + 1];
};

export const main = (argv) => {
  const [cmd, ...args] = argv;
  if (cmd === 'spec') return JSON.stringify(daemonSpec(flag(args, 'device')));
  if (cmd === 'key') return keyOf(resolveInputs(readSpec(args)));
  if (cmd === 'guest-key') {
    const spec = readSpec(args);
    const inputs = resolveInputs(spec);
    const names = readFileSync(join(flag(args, 'entry'), 'engine-files.txt'), 'utf8')
      .split(/\s+/)
      .filter(Boolean);
    const guest = guestKeyOf(inputs, names, cargoClosure(inputs.root), {
      root: inputs.root,
      patchkitOnly: patchkitOnlyDirs(inputs.root),
      keep: flag(args, 'keep'),
    });
    // with the key of the device's core library: the guest key of a host that loads that library
    const core = flag(args, 'core-key');
    return core === undefined ? guest : sha256Text(`${guest}\ncore ${core}`);
  }
  if (cmd === 'build-key') {
    const inputs = resolveInputs(readSpec(args));
    return buildKeyOf(inputs, inputs.root, flag(args, 'core-key') ?? '');
  }
  if (cmd === 'audit') {
    const inputs = resolveInputs(readSpec(args));
    const target = flag(args, 'target-dir');
    const text = readFileSync(flag(args, 'depfile'), 'utf8');
    const daemon = args.includes('--daemon');
    const names = repoFilesOfDepfile(text, inputs.root, target);
    return JSON.stringify({
      missing: audit(inputs, text, target, inputs.root),
      // the daemon only: the engine read no control file, every crate it links is named in SOURCE_GLOBS
      control: daemon
        ? engineAudit(repoFilesOfDepfile(readFileSync(engineDepfile(target), 'utf8'), inputs.root, target))
        : [],
      crates: daemon ? crateListProblems(inputs.root) : [],
      files: names,
      engineFiles: daemon ? engineFiles(names, inputs.root) : [],
    });
  }
  if (cmd === 'nodsp-key') {
    writeFileSync(flag(args, 'out'), `${nodspKey(flag(args, 'depfile'), flag(args, 'target-dir'))}\n`);
    return null;
  }
  throw new Error(`usage: emud-key.mjs spec|key|guest-key|build-key|audit|nodsp-key (got ${cmd})`);
};

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    const out = main(process.argv.slice(2));
    if (out !== null) console.log(out);
  } catch (error) {
    console.error(`emud-key: ${error.message}`);
    process.exit(2);
  }
}
