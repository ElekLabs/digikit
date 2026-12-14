// Cache key and input audit of the SHARC core library (tools/devtools/core_store.py): the one owner of what the key of the library covers, beside the
// daemon key of emud-key.mjs (it reuses its hashing, `resolveInputs`, `keyOf` and `audit`).
//
//   node tools/nx/core-key.mjs key   < PLAN        prints {key, legacy, flags}: the store key, the key of an entry from before the Cargo.lock projection
//   node tools/nx/core-key.mjs audit --depfile FILE --target-dir DIR < PLAN    prints the dependency-file entries that the key does not cover
//
// PLAN is `{ root?, argv, env, gen, profdata, instrument, triple, rustc }`: the cargo call that builds the library (core_store.py `build_plan`), its
// generated core directory, the PGO profile or the instrumentation directory, the target triple and `rustc -vV`. The key is a sha256 over the argv without
// the target dir, the rustc flag and cargo profile variables of the environment (the profile path replaced by its content), the core sources, every
// generated file, the Cargo resolution (the local crates when cargo proves the library reaches nothing else, else Cargo.lock), the profile and rustc.
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { sha256Text } from '../devtools/pgo/python-json.mjs';
import { audit, canonical, genRecord, hashed, keyOf, resolveInputs, resolved } from './emud-key.mjs';

const ROOT = resolve(fileURLToPath(new URL('.', import.meta.url)), '..', '..');
const CRATE = 'packages/emulator/sharc-core-lib';
const CORE_CRATES = [CRATE, 'packages/emulator/sharc-gen', 'packages/emulator/sharc-rt'];
// git pathspecs (glob magic) of the repository files cargo reads for the library.
const CORE_SOURCE_GLOBS = [
  'Cargo.toml',
  'rust-toolchain',
  'rust-toolchain.toml',
  '.cargo/**',
  ...CORE_CRATES.map((c) => `${c}/**`),
];
const LOCK_CLOSURE = 'cargo-lock-closure';
const RUSTFLAG_VARS = ['RUSTFLAGS', 'CARGO_ENCODED_RUSTFLAGS', 'CARGO_BUILD_RUSTFLAGS'];
// Compiler wrappers change the built code too; CARGO_TARGET_<TRIPLE>_* (rustflags, linker, runner) is matched by prefix.
const WRAPPER_VARS = ['RUSTC_WRAPPER', 'RUSTC_WORKSPACE_WRAPPER'];

/**
 * The Cargo resolution of the library as a key part: the workspace crates it reaches with their versions and features, or null when it reaches anything
 * else (a registry crate, a path outside CORE_CRATES) or cargo's answer is malformed, so Cargo.lock stays an input. Dev edges are followed too: extra
 * dependencies only force the conservative fallback, never a narrower key.
 * @param {{ packages: object[], resolve: { root: string, nodes: object[] } } | undefined} meta `cargo metadata` output
 * @returns {string | null} the canonical text of `{crate: [version, features]}`
 */
export const localResolution = (meta, root) => {
  try {
    const packages = new Map(meta.packages.map((p) => [p.id, p]));
    const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
    const allowed = new Map(CORE_CRATES.map((crate) => [resolved(join(root, crate, 'Cargo.toml')), crate]));
    const found = {};
    const pending = [meta.resolve.root];
    while (pending.length) {
      const id = pending.pop();
      const pkg = packages.get(id);
      const node = nodes.get(id);
      const crate = allowed.get(resolved(pkg.manifest_path));
      if (crate === undefined || pkg.source !== null) return null;
      if (!(crate in found)) {
        found[crate] = [pkg.version, [...node.features].sort()];
        pending.push(...node.dependencies);
      }
    }
    return CRATE in found ? canonical(found) : null;
  } catch {
    return null;
  }
};

/** The spec (emud-key.mjs `resolveInputs`) of a plan; `metadata` is `cargo metadata` of the library (asked once, injected). */
export const coreSpec = (plan, metadata) => {
  const root = plan.root ?? ROOT;
  const argv = [...plan.argv];
  const at = argv.indexOf('--target-dir');
  if (at >= 0) argv.splice(at, 2); // a path of this tree, not an input
  const flags = { argv: argv.join(' '), triple: plan.triple, profile: 'release' };
  for (const [name, original] of Object.entries(plan.env)) {
    if (!(RUSTFLAG_VARS.includes(name) || WRAPPER_VARS.includes(name) || /^CARGO_(PROFILE|TARGET)_/.test(name)))
      continue;
    let value = original;
    if (plan.profdata)
      value = value.replaceAll(resolved(plan.profdata), '<profdata>').replaceAll(plan.profdata, '<profdata>');
    if (plan.instrument) value = value.replaceAll(plan.instrument, '<raw>'); // a lane path
    flags[`env:${name}`] = value;
  }
  flags.pgo = plan.profdata ? 'profdata' : plan.instrument ? 'instrument' : 'plain';
  const files = {};
  const closure = localResolution(metadata(), root);
  if (closure === null) files['Cargo.lock'] = join(root, 'Cargo.lock');
  else flags[LOCK_CLOSURE] = closure;
  return {
    root,
    globs: CORE_SOURCE_GLOBS,
    files,
    gen: { gen: plan.gen },
    profdata: plan.profdata ?? null,
    rustc: plan.rustc,
    flags,
  };
};

/**
 * The guest key of the library: what it computes, without how it is built. The core sources, the generated files and the Cargo resolution, and neither the
 * profile, `rustc -vV`, the cargo call nor the rustflags (the header leaves the PGO flags out: a profile-guided library and a plain one emulate alike). A
 * device test follows this key, not the store key, so a retrain or a flag edit leaves it alone.
 */
export const coreGuestKey = (spec) => {
  const inputs = resolveInputs(spec);
  return sha256Text(
    canonical({
      version: 1,
      kind: 'core-guest',
      files: hashed(Object.entries(inputs.files)),
      gen: genRecord(inputs.gen),
      closure: spec.flags[LOCK_CLOSURE] ?? null,
    }),
  );
};

/** The same inputs as they were keyed before the projection (Cargo.lock as a file, no closure flag); undefined for a plan keyed by Cargo.lock already. */
export const legacySpec = (spec) => {
  if (!(LOCK_CLOSURE in spec.flags)) return undefined;
  const { [LOCK_CLOSURE]: _closure, ...flags } = spec.flags;
  return { ...spec, flags, files: { ...spec.files, 'Cargo.lock': join(spec.root, 'Cargo.lock') } };
};

/** `cargo metadata` of the library, from the same cargo that builds it; a cargo that cannot run is an error (a silent Cargo.lock key would differ between resolves). */
const cargoMetadata = (plan) => {
  const root = plan.root ?? ROOT;
  const at = plan.argv.indexOf('--features');
  const features = at >= 0 ? plan.argv.slice(at, at + 2) : [];
  const argv = [
    ...plan.argv.slice(0, plan.argv.indexOf('build')),
    'metadata', '--format-version', '1', '--locked', '--offline', '--filter-platform', plan.triple,
    '--manifest-path', `${CRATE}/Cargo.toml`, ...features,
  ]; // prettier-ignore
  const done = spawnSync(argv[0], argv.slice(1), { cwd: root, env: plan.env, encoding: 'utf8', maxBuffer: 1 << 28 });
  if (done.status !== 0)
    throw new Error(`cargo metadata for ${CRATE} failed (${(done.stderr || done.error?.message || '').trim()})`);
  try {
    return JSON.parse(done.stdout);
  } catch {
    return undefined;
  }
};

const flag = (args, name) => args[args.indexOf(`--${name}`) + 1];

export const main = (argv, { read = () => readFileSync(0, 'utf8'), metadata = cargoMetadata } = {}) => {
  const [cmd, ...args] = argv;
  const plan = JSON.parse(read());
  const spec = coreSpec(plan, () => metadata(plan));
  if (cmd === 'key') {
    const legacy = legacySpec(spec);
    return JSON.stringify({
      key: keyOf(resolveInputs(spec)),
      legacy: legacy ? keyOf(resolveInputs(legacy)) : null,
      guest: coreGuestKey(spec),
      flags: spec.flags,
    });
  }
  if (cmd === 'audit') {
    const inputs = resolveInputs(spec);
    return JSON.stringify(
      audit(inputs, readFileSync(flag(args, 'depfile'), 'utf8'), flag(args, 'target-dir'), inputs.root),
    );
  }
  throw new Error(`usage: core-key.mjs key|audit (got ${cmd})`);
};

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    console.log(main(process.argv.slice(2)));
  } catch (error) {
    console.error(`core-key: ${error.message}`);
    process.exit(2);
  }
}
