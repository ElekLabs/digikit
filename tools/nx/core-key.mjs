// Cache key and input audit of the SHARC core library (tools/devtools/core_store.py): the one owner of what the key of the library covers, beside the
// daemon key of emud-key.mjs (it reuses its hashing, `resolveInputs`, `keyOf` and `audit`).
//
//   node tools/nx/core-key.mjs key   < PLAN        prints {key, guest, flags}: the store key, the guest key
//   node tools/nx/core-key.mjs audit --depfile FILE --target-dir DIR < PLAN    prints the dependency-file entries that the key does not cover
//
// PLAN is `{ root?, argv, env, gen, profdata, instrument, triple, rustc }`: the cargo call that builds the library (core_store.py `build_plan`), its
// generated core directory, the PGO profile or the instrumentation directory, the target triple and `rustc -vV`. The key is a sha256 over the argv without
// the target dir, the rustc flag and cargo profile variables of the environment (the profile path replaced by its content), the core sources, every
// generated file, the Cargo.lock and root Cargo.toml slice of the library, the profile and rustc.
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { sha256Text } from '../devtools/pgo/python-json.mjs';
import { sliceOfPackages } from './cargo-lock-slice.mjs';
import { audit, canonical, keyOf, resolveInputs, resolved, withoutPgo } from './emud-key.mjs';

const ROOT = resolve(fileURLToPath(new URL('.', import.meta.url)), '..', '..');
const PACKAGE = 'sharc-core-lib';
const CORE_CRATES = ['packages/emulator/sharc-core-lib', 'packages/emulator/sharc-gen', 'packages/emulator/sharc-rt'];
// git pathspecs (glob magic) of the repository files cargo reads for the library.
const CORE_SOURCE_GLOBS = ['rust-toolchain', 'rust-toolchain.toml', '.cargo/**', ...CORE_CRATES.map((c) => `${c}/**`)];
// Cargo.toml and Cargo.lock are not in the list: the key holds their slice for the library (`LOCK_SLICE`, tools/nx/cargo-lock-slice.mjs).
const LOCK_SLICE = 'cargo-lock-slice';
const RUSTFLAG_VARS = ['RUSTFLAGS', 'CARGO_ENCODED_RUSTFLAGS', 'CARGO_BUILD_RUSTFLAGS'];
// Compiler wrappers change the built code too; CARGO_TARGET_<TRIPLE>_* (rustflags, linker, runner) is matched by prefix.
const WRAPPER_VARS = ['RUSTC_WRAPPER', 'RUSTC_WORKSPACE_WRAPPER'];

/** The spec (emud-key.mjs `resolveInputs`) of a plan. */
export const coreSpec = (plan) => {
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
  flags[LOCK_SLICE] = sliceOfPackages([PACKAGE], root);
  return {
    root,
    globs: CORE_SOURCE_GLOBS,
    files: {},
    gen: { gen: plan.gen },
    profdata: plan.profdata ?? null,
    rustc: plan.rustc,
    flags,
  };
};

/**
 * The guest key of the library: its store key without the PGO profile and its flags (`withoutPgo`: `-Cprofile-use` / `-Cprofile-generate`, the profile path
 * and content). Sources, generated files, the Cargo resolution, rustc and every other flag stay. A device test follows this key, not the store key, so a
 * retrain leaves it alone.
 */
export const coreGuestKey = (spec, list) =>
  sha256Text(canonical({ version: 1, kind: 'core-guest', key: keyOf(withoutPgo(resolveInputs(spec, list))) }));

const flag = (args, name) => args[args.indexOf(`--${name}`) + 1];

export const main = (argv, { read = () => readFileSync(0, 'utf8'), list } = {}) => {
  const [cmd, ...args] = argv;
  const plan = JSON.parse(read());
  const spec = coreSpec(plan);
  if (cmd === 'key') {
    return JSON.stringify({
      key: keyOf(resolveInputs(spec, list)),
      guest: coreGuestKey(spec, list),
      flags: spec.flags,
    });
  }
  if (cmd === 'audit') {
    const inputs = resolveInputs(spec, list);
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
