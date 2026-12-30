// Proves that a cached cargo result is complete: every file and variable cargo read for a crate is an input of its target. The cached
// `rust-tests` and `rust-clippy` targets run it last, so a result with an undeclared read fails and Nx never stores it.
//
//   node tools/nx/cargo-depfiles.mjs tests|clippy CRATE...   the named crates (what the targets run)
//   node tools/nx/cargo-depfiles.mjs                         every cached crate and the daemon build
//   node tools/nx/cargo-depfiles.mjs runtime                 the runtime's unit tests (core/runtime:rust-tests, -integration)
//
// Only the units of THIS build are judged, as cargo names them in its `--message-format=json` stream (the same build again, all fresh):
// a target dir also holds the dep-info of other and older builds.
//
// Not seen: what a build script or a test reads at run time (`std::fs`) without a `rerun-if-changed` line. A cached crate must have none.
import { spawnSync } from 'node:child_process';
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { basename, dirname, join, matchesGlob, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { pathDeps, workspaceMembers } from './cargo-members.mjs';
import { cachedTestArgs, clippyCached, crates, crateTables, declaredReads } from './crate-config.mjs';
import { ENV_INPUTS } from './rust-inputs.mjs';
import { targetDir } from './rust-env.mjs';
import { read } from './toml.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const WS = '{workspaceRoot}/';
const under = (path, r) => path === r || path.startsWith(r + '/');
const rel = (p) => relative(root, resolve(root, p));

// The profile dirs of the cached targets: `rust-tests` builds into dist/cargo-tests (release), `rust-clippy` into the no-core target dir (dev).
const PROFILE_DIRS = { tests: join(root, 'dist/cargo-tests/release'), clippy: join(targetDir(''), 'debug') };

const byName = new Map(workspaceMembers(root).map((r) => [read(root, join(r, 'Cargo.toml')).package.name, r]));
const nameOfRoot = new Map([...byName].map(([n, r]) => [r, n]));

const closure = (name) => {
  const seen = new Set();
  const visit = (n) => {
    if (seen.has(n) || !byName.has(n)) return;
    seen.add(n);
    for (const d of pathDeps(root, byName.get(n))) if (nameOfRoot.has(d)) visit(nameOfRoot.get(d));
  };
  visit(name);
  return [...seen];
};

/** The files and the `# env-dep` variable names of a dep-info text. */
export const parseDepFile = (text) => {
  const files = [];
  const env = [];
  for (const line of text.replace(/\\\r?\n/g, ' ').split('\n')) {
    if (line.startsWith('# env-dep:')) {
      env.push(line.slice(10).split('=')[0]);
      continue;
    }
    let rest;
    const i = line.indexOf(': ');
    if (i >= 0) rest = line.slice(i + 2);
    else if (line.endsWith(':')) rest = '';
    else continue;
    for (const part of rest.split(/(?<!\\) +/)) {
      const p = part.replaceAll('\\ ', ' ');
      if (p && !files.includes(p)) files.push(p);
    }
  }
  return { files, env };
};

/** The paths and variables a build script's `output` file asks cargo to watch, and the variables it sets for the crate (`cargo:` and `cargo::`). */
export const parseBuildOutput = (text) => {
  const out = { files: [], env: [], sets: [] };
  for (const m of text.matchAll(/^cargo::?(rerun-if-changed|rerun-if-env-changed|rustc-env)=(.*)$/gm))
    out[{ 'rerun-if-changed': 'files', 'rerun-if-env-changed': 'env', 'rustc-env': 'sets' }[m[1]]].push(
      m[1] === 'rustc-env' ? m[2].split('=')[0] : m[2].trim(),
    );
  return out;
};

/**
 * What one build made, from its `--message-format=json` stream (fresh units too): per compiled unit its package directory and where its
 * dep-info can be, and per build script run of a path package its `output` file. Build script binaries are left out.
 */
export const parseBuild = (messages) => {
  const units = [];
  const scripts = [];
  const dirOf = (id) => (id.startsWith('path+file:') ? fileURLToPath(id.slice(5).replace(/#.*$/, '')) : undefined);
  for (const line of messages.split('\n')) {
    if (!line.startsWith('{')) continue;
    const m = JSON.parse(line);
    if (m.reason === 'compiler-artifact' && !m.target.kind.includes('custom-build')) {
      // `deps/libfoo-HASH.rlib` and `deps/foo-HASH` have `deps/foo-HASH.d`; an uplifted `release/foo` has `release/foo.d`
      const depFiles = m.filenames.flatMap((f) => {
        const stem = basename(f).replace(/\.(rlib|rmeta|dylib|so|a|wasm|exe)$/, '');
        return [...new Set([stem.replace(/^lib/, ''), stem])].map((s) => join(dirname(f), `${s}.d`));
      });
      units.push({ name: m.target.name, dir: dirOf(m.package_id), depFiles, executable: m.executable });
    } else if (m.reason === 'build-script-executed' && dirOf(m.package_id)) {
      scripts.push({ dir: dirOf(m.package_id), output: join(dirname(m.out_dir), 'output') });
    }
  }
  return { units, scripts };
};

// An uplifted binary (`release/foo`, `examples/foo`) may have no `foo.d` beside it and names no hash: its dep-info is that of the same
// bytes under the hashed name.
const twinDepFiles = (file) => {
  const stem = basename(file).replaceAll('-', '_');
  const bytes = readFileSync(file);
  return [join(dirname(file), 'deps'), dirname(file)]
    .filter((dir) => existsSync(dir))
    .flatMap((dir) => readdirSync(dir).map((f) => join(dir, f)))
    .filter((f) => basename(f).replace(/-[0-9a-f]{16}\.d$/, '') === stem && f.endsWith('.d'))
    .filter((f) => existsSync(f.slice(0, -2)) && readFileSync(f.slice(0, -2)).equals(bytes));
};

// The dep-info of units of a build; a unit without one is a problem, for nothing then proves what it read.
const readUnits = (units, problems) =>
  units.flatMap((u) => {
    const found = u.depFiles.filter((f) => existsSync(f));
    // cargo writes an uplifted binary's `foo.d` itself, without the `# env-dep:` lines of rustc's file: read the twin's too
    if (u.executable && existsSync(u.executable))
      found.push(...twinDepFiles(u.executable).filter((f) => !found.includes(f)));
    if (!found.length) problems.push(`${u.name}: no dep-info for this build (looked for ${u.depFiles.join(', ')})`);
    return found.map((f) => ({ file: basename(f), dir: u.dir, ...parseDepFile(readFileSync(f, 'utf8')) }));
  });

// The messages of the build a cached target just made: the same cargo command again, which compiles nothing.
const replay = (file, args) => {
  const done = spawnSync(file, args, {
    cwd: root,
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'inherit'],
    maxBuffer: 1 << 29,
  });
  if (done.status !== 0) throw new Error(`cargo-depfiles: ${file} ${args.join(' ')} failed`);
  return done.stdout;
};

const testMessages = (name) => {
  const rust = read(root, 'mise.toml').tools.rust;
  const args = ['run', rust, 'cargo', 'test', '--no-run', ...cachedTestArgs(name).split(' ')];
  return replay('rustup', [...args, '--message-format=json']);
};

// Set by cargo itself (the profile and target are inputs through `rustc -vV` and cargo-profile-env.mjs) or declared.
const CARGO_SET = /^(CARGO_|CLIPPY_|DEBUG$|OPT_LEVEL$|PROFILE$|TARGET$|HOST$|NUM_JOBS$|OUT_DIR$)/;

/**
 * The problems (strings) in the dep-info of the build `messages` (parseBuild) for crate `name`; empty when every read is an input.
 */
export function checkCrate(name, kind, messages) {
  const crateRoot = byName.get(name);
  const profileDir = PROFILE_DIRS[kind];
  const build = parseBuild(messages);
  const bad = [];
  const isMine = (dir) => dir !== undefined && rel(dir) === crateRoot;
  const mine = readUnits(
    build.units.filter((u) => isMine(u.dir)),
    bad,
  )
    // the first file of a clippy dep-info is its configuration (`clippy.toml`)
    .map((u) => ({ ...u, files: u.files.filter((f, i) => !(i === 0 && /(^|\/)clippy\.toml$/.test(f))) }));
  if (!mine.length) return [...bad, `${name}: no ${kind} dep-info: nothing proves what the run read`];

  const inClosure = closure(name);
  const reads = declaredReads(root, crateRoot);
  const extras = reads.filter((e) => typeof e === 'string' && !e.startsWith('!')).map((e) => e.replace(WS, ''));
  const declared = new Set([...ENV_INPUTS, ...reads.flatMap((e) => e.env ?? [])]);
  const fileOk = (path) =>
    [
      path.startsWith('..'),
      under(path, 'dist'),
      // build script output (OUT_DIR): on CI the target dir is not under dist/
      under(path, join(rel(profileDir), 'build')),
      ['Cargo.toml', 'Cargo.lock'].includes(path),
      inClosure.some((c) => under(path, byName.get(c))),
      extras.some((e) => matchesGlob(path, e)),
    ].some(Boolean);

  const hasBuildScript = existsSync(join(root, crateRoot, 'build.rs'));
  const output = build.scripts.find((r) => isMine(r.dir) && existsSync(r.output))?.output;
  const script = output ? parseBuildOutput(readFileSync(output, 'utf8')) : { files: [], env: [], sets: [] };
  const envOk = (v) => CARGO_SET.test(v) || declared.has(v) || script.sets.includes(v);

  if (hasBuildScript && !output) bad.push(`${name}: has a build.rs but cargo left no build output`);
  for (const { file, files, env } of mine) {
    for (const f of files) if (!fileOk(rel(f))) bad.push(`${name}: reads ${rel(f)}, not an input (${file})`);
    for (const v of env) if (!envOk(v)) bad.push(`${name}: reads env ${v}, not an input (${file})`);
  }
  for (const f of script.files)
    if (!fileOk(rel(join(crateRoot, f)))) bad.push(`${name}: build.rs watches ${f}, not an input`);
  for (const v of script.env) if (!envOk(v)) bad.push(`${name}: build.rs watches env ${v}, not an input`);
  return bad;
}

// The cached crates of each kind.
const CACHED = {
  tests: () => {
    const { HERMETIC, LIB_TESTS } = crateTables();
    return [...Object.keys(HERMETIC), ...Object.keys(LIB_TESTS)];
  },
  clippy: () =>
    crates()
      .map((c) => c.name)
      .filter(clippyCached),
};

/** The problems of a clippy run of crate `name` (runCrate of clippy.mjs): one that did not complete proves nothing. */
export const clippyProblems = (name, { incomplete, stdout }) =>
  incomplete
    ? [`${name}: cargo clippy exited with an error: the input check needs a run that completed`]
    : checkCrate(name, 'clippy', stdout);

const clippyRun = async (name) => (await import('./clippy.mjs')).runCrate(name, byName.get(name));

// The daemon: every repository file the build read is in a crate of digi-control's graph (the `^default` input) or matches
// `nodspExtra` in the project.json of digi-control. Cargo reads `tests.rs` and `README.md` files of the crates too (module and doc includes), so `production` is not enough.
// A directory read as a whole (devices) is covered by a glob below it.
const checkDaemon = (bad) => {
  const depFile = join(targetDir('', 'cfprof'), 'release/digi-emud.d');
  if (!existsSync(depFile)) {
    bad.push(`digi-emud: no dep-info at ${relative(root, depFile)} (run digi-control:daemon-nodsp)`);
    return 0;
  }
  const inClosure = closure('digi-control');
  const control = crates().find((c) => c.name === 'digi-control');
  const extras = control.config.namedInputs.nodspExtra.map((e) => e.replace(WS, ''));
  let count = 0;
  for (const dep of parseDepFile(readFileSync(depFile, 'utf8')).files) {
    const path = rel(dep);
    if (path.startsWith('..') || under(path, 'dist') || under(path, 'out')) continue;
    count++;
    const ok =
      inClosure.some((c) => under(path, byName.get(c))) ||
      extras.some((e) => matchesGlob(path, e) || matchesGlob(`${path}/x`, e));
    if (!ok) bad.push(`digi-emud: ${path}`);
  }
  return count;
};

const RUNTIME_CRATE = 'runtime/core/src/rs';

const runtimeMessages = () =>
  replay('node', [
    'tools/nx/rust-env.mjs',
    '--variant',
    'host-dkrt',
    '--',
    'cargo',
    'test',
    '--manifest-path',
    `${RUNTIME_CRATE}/Cargo.toml`,
    '--lib',
    '--offline',
    '--locked',
    '--no-run',
    '--message-format=json',
  ]);

// `core/runtime:rust-tests` has its own workspace and its inputs are the globs of the named input `rustTestSources`. A file that the
// compiler read or a build script watches outside them could change under a cached pass, so it fails.
export const checkRuntimeTests = (messages) => {
  const project = 'runtime/core';
  const crate = RUNTIME_CRATE;
  const globs = JSON.parse(readFileSync(join(root, project, 'project.json'), 'utf8'))
    .namedInputs.rustTestSources.filter((e) => typeof e === 'string')
    .map((e) => e.replace(WS, ''));
  const excluded = globs.filter((e) => e.startsWith('!')).map((e) => e.slice(1));
  const included = globs.filter((e) => !e.startsWith('!'));
  const target = targetDir('', 'host-dkrt');
  const build = parseBuild(messages);
  const problems = [];
  const files = readUnits(build.units, problems)
    .flatMap((u) => u.files)
    .map((f) => resolve(root, crate, f));
  // what the build scripts of the path crates ask cargo to watch (the C of dkrt-focus, the declarations of dkdecl)
  for (const { dir, output } of build.scripts)
    if (existsSync(output))
      files.push(...parseBuildOutput(readFileSync(output, 'utf8')).files.map((f) => resolve(dir, f)));
  // a watched path may be gone; a watched directory is covered by the globs below it
  const readFiles = files.filter((f) => existsSync(f) && statSync(f).isFile()).map(rel);
  if (!readFiles.some((f) => under(f, crate))) return [...problems, `no dep-info of ${crate}`];
  const covered = (path) =>
    [
      path.startsWith('..'),
      under(path, 'dist'),
      under(path, rel(target)),
      included.some((e) => matchesGlob(path, e)) && !excluded.some((e) => matchesGlob(path, e)),
    ].some(Boolean);
  const unlisted = [...new Set(readFiles.filter((f) => !covered(f)))];
  return [...problems, ...unlisted.map((f) => `core/runtime:rust-tests: reads ${f}, not an input`)];
};

const main = async (argv) => {
  const [kind, ...names] = argv;
  if (kind === 'runtime') {
    const unlisted = checkRuntimeTests(runtimeMessages());
    if (unlisted.length) {
      console.error(unlisted.join('\n'));
      process.exit(1);
    }
    console.log('cargo-depfiles: the runtime tests read only their inputs');
    return;
  }
  if (kind && !CACHED[kind]) {
    console.error('usage: node tools/nx/cargo-depfiles.mjs [tests|clippy CRATE...]');
    process.exit(2);
  }
  const bad = [];
  let checks = 0;
  for (const k of kind ? [kind] : Object.keys(CACHED))
    for (const name of names.length ? names : CACHED[k]()) {
      if (!byName.has(name)) continue;
      checks++;
      bad.push(
        ...(k === 'tests' ? checkCrate(name, k, testMessages(name)) : clippyProblems(name, await clippyRun(name))),
      );
    }
  const daemon = kind ? undefined : checkDaemon(bad);
  if (bad.length) {
    console.error(bad.join('\n'));
    process.exit(1);
  }
  console.log(
    `cargo-depfiles: ${checks} crate checks covered${daemon === undefined ? '' : `; digi-emud: ${daemon} files covered`}`,
  );
};

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) await main(process.argv.slice(2));
