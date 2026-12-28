// Proves that a cached cargo result is complete: every file and variable cargo read for a crate is an input of its target. The cached
// `rust-tests` and `rust-clippy` targets run it last, so a result with an undeclared read fails and Nx never stores it.
//
//   node tools/nx/cargo-depfiles.mjs tests|clippy CRATE...   the named crates (what the targets run)
//   node tools/nx/cargo-depfiles.mjs                         every cached crate and the daemon build
//   node tools/nx/cargo-depfiles.mjs runtime                 the runtime's unit tests (core/runtime:rust-tests, -integration)
//
// Not seen: what a build script or a test reads at run time (`std::fs`) without a `rerun-if-changed` line. HERMETIC crates must have none.
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { dirname, join, matchesGlob, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { workspaceMembers } from './cargo-members.mjs';
import {
  DAEMON_NODSP_EXTRA,
  ENV_INPUTS,
  clippyCached,
  declaredReads,
  HERMETIC,
  LIB_TESTS,
  pathDeps,
} from './cargo.mjs';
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

// The newest run of a package's build script: `build/<package>-<hash>/output` of the profile dir.
const buildOutput = (profileDir, packageName) => {
  const dir = join(profileDir, 'build');
  return (existsSync(dir) ? readdirSync(dir) : [])
    .filter((d) => d.replace(/-[0-9a-f]{16}$/, '') === packageName && existsSync(join(dir, d, 'output')))
    .map((d) => join(dir, d, 'output'))
    .toSorted((a, b) => statSync(b).mtimeMs - statSync(a).mtimeMs)[0];
};

// Set by cargo itself (the profile and target are inputs through `rustc -vV` and cargo-profile-env.mjs) or declared.
const CARGO_SET = /^(CARGO_|CLIPPY_|DEBUG$|OPT_LEVEL$|PROFILE$|TARGET$|HOST$|NUM_JOBS$|OUT_DIR$)/;

/** The problems (strings) in the dep-info `kind` ('tests' or 'clippy') left for crate `name`; empty when every read is an input. */
export function checkCrate(name, kind) {
  const crateRoot = byName.get(name);
  const profileDir = PROFILE_DIRS[kind];
  const depsDir = join(profileDir, 'deps');
  const mine = (existsSync(depsDir) ? readdirSync(depsDir) : [])
    .filter((f) => f.endsWith('.d'))
    .map((f) => ({ file: f, ...parseDepFile(readFileSync(join(depsDir, f), 'utf8')) }))
    // the first file of a clippy dep-info is its configuration (`clippy.toml`); the crate's own source follows
    .map((u) => ({ ...u, files: u.files.filter((f, i) => !(i === 0 && /(^|\/)clippy\.toml$/.test(f))) }))
    .filter((u) => u.files[0] && under(rel(u.files[0]), crateRoot));
  if (!mine.length)
    return [`${name}: no ${kind} dep-info in ${relative(root, depsDir)}: nothing proves what the run read`];

  const crates = closure(name);
  const reads = declaredReads(root, crateRoot, name);
  const extras = reads.filter((e) => typeof e === 'string' && !e.startsWith('!')).map((e) => e.replace(WS, ''));
  const declared = new Set([...ENV_INPUTS, ...reads.flatMap((e) => e.env ?? [])]);
  const fileOk = (path) =>
    [
      path.startsWith('..'),
      under(path, 'dist'),
      // build script output (OUT_DIR): on CI the target dir is not under dist/
      under(path, join(rel(profileDir), 'build')),
      ['Cargo.toml', 'Cargo.lock'].includes(path),
      crates.some((c) => under(path, byName.get(c))),
      extras.some((e) => matchesGlob(path, e)),
    ].some(Boolean);

  const hasBuildScript = existsSync(join(root, crateRoot, 'build.rs'));
  const output = hasBuildScript && buildOutput(profileDir, name);
  const build = output ? parseBuildOutput(readFileSync(output, 'utf8')) : { files: [], env: [], sets: [] };
  const envOk = (v) => CARGO_SET.test(v) || declared.has(v) || build.sets.includes(v);

  const bad = [];
  if (hasBuildScript && !output)
    bad.push(`${name}: has a build.rs but cargo left no build output in ${relative(root, profileDir)}/build`);
  for (const { file, files, env } of mine) {
    for (const f of files) if (!fileOk(rel(f))) bad.push(`${name}: reads ${rel(f)}, not an input (${file})`);
    for (const v of env) if (!envOk(v)) bad.push(`${name}: reads env ${v}, not an input (${file})`);
  }
  for (const f of build.files)
    if (!fileOk(rel(join(crateRoot, f)))) bad.push(`${name}: build.rs watches ${f}, not an input`);
  for (const v of build.env) if (!envOk(v)) bad.push(`${name}: build.rs watches env ${v}, not an input`);
  return bad;
}

// The cached crates of each kind: the rust-tests targets of HERMETIC and LIB_TESTS crates, the rust-clippy targets of HERMETIC crates.
const CACHED = {
  tests: () => [...Object.keys(HERMETIC), ...Object.keys(LIB_TESTS)],
  clippy: () => Object.keys(HERMETIC).filter(clippyCached),
};

// The daemon: every repository file the build read is in a crate of digi-control's graph (the `^default` input) or matches
// DAEMON_NODSP_EXTRA. Cargo reads `tests.rs` and `README.md` files of the crates too (module and doc includes), so `production` is not enough.
// A directory read as a whole (devices) is covered by a glob below it.
const checkDaemon = (bad) => {
  const depFile = join(targetDir('', 'cfprof'), 'release/digi-emud.d');
  if (!existsSync(depFile)) {
    bad.push(`digi-emud: no dep-info at ${relative(root, depFile)} (run digi-control:daemon-nodsp)`);
    return 0;
  }
  const crates = closure('digi-control');
  const extras = DAEMON_NODSP_EXTRA.map((e) => e.replace(WS, ''));
  let count = 0;
  for (const dep of parseDepFile(readFileSync(depFile, 'utf8')).files) {
    const path = rel(dep);
    if (path.startsWith('..') || under(path, 'dist') || under(path, 'out')) continue;
    count++;
    const ok =
      crates.some((c) => under(path, byName.get(c))) ||
      extras.some((e) => matchesGlob(path, e) || matchesGlob(`${path}/x`, e));
    if (!ok) bad.push(`digi-emud: ${path}`);
  }
  return count;
};

// `core/runtime:rust-tests` has its own workspace and its inputs are the globs of the named input `rustTestSources`. A file that the
// compiler read or a build script watches outside them could change under a cached pass, so it fails.
const checkRuntimeTests = () => {
  const project = 'runtime/core';
  const crate = `${project}/src/rs`;
  const globs = JSON.parse(readFileSync(join(root, project, 'project.json'), 'utf8'))
    .namedInputs.rustTestSources.filter((e) => typeof e === 'string')
    .map((e) => e.replace(WS, ''));
  const excluded = globs.filter((e) => e.startsWith('!')).map((e) => e.slice(1));
  const included = globs.filter((e) => !e.startsWith('!'));
  const target = targetDir('', 'host-dkrt');
  const profileDir = join(target, 'debug');
  const depsDir = join(profileDir, 'deps');
  const files = (existsSync(depsDir) ? readdirSync(depsDir) : [])
    .filter((f) => f.endsWith('.d'))
    .flatMap((f) => parseDepFile(readFileSync(join(depsDir, f), 'utf8')).files)
    .map((f) => resolve(root, crate, f));
  // what the build scripts of the path crates ask cargo to watch (the C of dkrt-focus, the declarations of dkdecl)
  const crates = new Set([crate]);
  for (const c of crates) for (const d of pathDeps(root, c)) crates.add(d);
  for (const c of crates) {
    const output =
      existsSync(join(root, c, 'build.rs')) && buildOutput(profileDir, read(root, join(c, 'Cargo.toml')).package.name);
    if (output) files.push(...parseBuildOutput(readFileSync(output, 'utf8')).files.map((f) => resolve(root, c, f)));
  }
  // a dep-info of an earlier build may name a file that is gone; a watched directory is covered by the globs below it
  const readFiles = files.filter((f) => existsSync(f) && statSync(f).isFile()).map(rel);
  if (!readFiles.some((f) => under(f, crate))) return [`no dep-info of ${crate} in ${relative(root, depsDir)}`];
  const covered = (path) =>
    [
      path.startsWith('..'),
      under(path, 'dist'),
      under(path, rel(target)),
      included.some((e) => matchesGlob(path, e)) && !excluded.some((e) => matchesGlob(path, e)),
    ].some(Boolean);
  return [...new Set(readFiles.filter((f) => !covered(f)))].map(
    (f) => `core/runtime:rust-tests: reads ${f}, not an input`,
  );
};

const main = (argv) => {
  const [kind, ...names] = argv;
  if (kind === 'runtime') {
    const unlisted = checkRuntimeTests();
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
      bad.push(...checkCrate(name, k));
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

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) main(process.argv.slice(2));
