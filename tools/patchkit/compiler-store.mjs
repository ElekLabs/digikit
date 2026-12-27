#!/usr/bin/env node
// The compiler store: every built WebAssembly module toolchain of the clone, `<git common dir>/compiler-store/<recipe key>/`, shared by all
// worktrees. The recipe key is what a build is made from (the recipe files and the pins), the same on every host, so a toolchain is reused until
// that changes, whatever the Nx key does, and one that CI built serves every checkout (compiler-release.mjs). An entry appears by one rename of a
// whole copy.
//   compiler-store.mjs host               the host kind of the build (the wasi-sdk pins are per host)
//   compiler-store.mjs key                the recipe key
//   compiler-store.mjs stamp M68K_BIN     the stamp of a work folder: the recipe key, then what this host builds it with (gcc_wasm_build.sh)
//   compiler-store.mjs ensure WORK DIST   DIST carries this key: from itself, else from the store, else from the pinned release, else built from
//                                         source in WORK
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { cpSync, existsSync, mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = fileURLToPath(new URL('../..', import.meta.url));
export const RECIPE = [
  'gcc_wasm_build.sh',
  'gcc_wasm_pack.sh',
  'gcc_wasm_shim.h',
  'gcc-wasm.lock.json',
  'toolchain/pins.toml',
  'pk_toolchains.py',
];
/** The file of a packed toolchain that says which recipe made it. */
export const KEY_FILE = 'recipe.key';
const TOOLS = ['cc1', 'as', 'ld', 'nm', 'objcopy'];

export const sha256 = (...parts) => {
  const hash = createHash('sha256');
  for (const p of parts) hash.update(p);
  return hash.digest('hex');
};

export function hostTag(name = process.env.DIGI_WASM_HOST ?? `${process.platform}-${process.arch}`) {
  if (name === 'darwin-arm64' || name === 'arm64-macos') return 'arm64-macos';
  if (name === 'linux-x64' || name === 'x86_64-linux') return 'x86_64-linux';
  throw new Error(`no wasi-sdk pinned for the host ${name}; add it to gcc-wasm.lock.json`);
}

/** The key of the recipe as it is now. */
export const recipeKey = ({ root = ROOT } = {}) =>
  sha256(RECIPE.map((f) => `${f} ${sha256(readFileSync(join(root, 'tools/patchkit', f)))}`).join('\n'));

const nativeFiles = (m68k) =>
  ['m68k-elf-gcc', '../lib/libgcc-cf54418.a', 'm68k-elf-ld', 'm68k-elf-as'].map((f) => join(m68k, f));

/** The native m68k tools of `m68k`, which a source build needs; throws when they are not built. */
function nativeToolchain(m68k = join(ROOT, 'out/tools/m68k-elf/bin')) {
  const files = nativeFiles(m68k);
  if (!files.every((f) => existsSync(f)))
    throw new Error('the native m68k toolchain is not built: uv run python -m tools.patchkit.pk_toolchains m68k');
  return files;
}

/** What a work folder belongs to: the recipe key and what this host builds with, so that a build never resumes another's intermediates. */
export function workStamp({ root = ROOT, m68k } = {}) {
  const [gcc, ...native] = nativeToolchain(m68k);
  const version = execFileSync(gcc, ['--version'], { encoding: 'utf8' }).split('\n')[0];
  const host = sha256([version, ...native.map((f) => sha256(readFileSync(f))), `host ${hostTag()}`].join('\n'));
  return `${recipeKey({ root })} ${host}`;
}

/** Whether `folder` is a whole packed toolchain of `key`: an interrupted copy or cache replay is none. */
export function carries(folder, key) {
  try {
    if (readFileSync(join(folder, KEY_FILE), 'utf8').trim() !== key) return false;
    const { sha256: tools } = JSON.parse(readFileSync(join(folder, 'toolchain.json'), 'utf8'));
    return (
      existsSync(join(folder, 'libgcc-cf54418.a')) &&
      existsSync(join(folder, 'include')) &&
      sha256(...TOOLS.map((t) => readFileSync(join(folder, `${t}.wasm`)))) === tools
    );
  } catch {
    return false;
  }
}

/** A copy of `from` at `to` that appears whole, by one rename. */
function copyWhole(from, to) {
  const tmp = `${to}.tmp-${process.pid}`;
  mkdirSync(dirname(to), { recursive: true });
  rmSync(tmp, { recursive: true, force: true });
  try {
    cpSync(from, tmp, { recursive: true });
    renameSync(tmp, to);
  } finally {
    rmSync(tmp, { recursive: true, force: true });
  }
}

export class CompilerStore {
  #dir;

  constructor(dir) {
    this.#dir = dir;
  }

  has(key) {
    return existsSync(join(this.#dir, key));
  }

  /** Keep the toolchain in `from` as the entry of `key`; an entry that is there stays. */
  publish(key, from) {
    if (this.has(key)) return;
    try {
      copyWhole(from, join(this.#dir, key));
    } catch (e) {
      // another process published it meanwhile
      if (!this.has(key)) throw e;
    }
  }

  /** Replace `to` with the entry of `key`. */
  restore(key, to) {
    rmSync(to, { recursive: true, force: true });
    copyWhole(join(this.#dir, key), to);
  }
}

/** Whether only a download or a build from source (hours) gives `dist` the toolchain of `key`. */
export const sourceBuildNeeded = ({ key, dist, store }) => !carries(dist, key) && !store.has(key);

/**
 * Make `dist` the toolchain of `key`. `prebuilt()` puts a downloaded one into the store and says whether it did. `build()` builds and packs it from
 * source into `dist` and says which key the build used.
 * @returns {Promise<'current' | 'restored' | 'downloaded' | 'built'>}
 */
export async function ensureCompiler({ key, dist, store, prebuilt, build }) {
  if (carries(dist, key)) {
    store.publish(key, dist);
    return 'current';
  }
  if (store.has(key)) {
    store.restore(key, dist);
    return 'restored';
  }
  if (await prebuilt()) {
    store.restore(key, dist);
    return 'downloaded';
  }
  const made = build();
  writeFileSync(join(dist, KEY_FILE), `${made}\n`);
  store.publish(made, dist);
  return 'built';
}

/** The store of this clone. */
export function cloneStore(root = ROOT) {
  const common = execFileSync('git', ['-C', root, 'rev-parse', '--path-format=absolute', '--git-common-dir'], {
    encoding: 'utf8',
  });
  return new CompilerStore(join(common.trim(), 'compiler-store'));
}

async function main([command, ...args]) {
  if (command === 'host') return console.log(hostTag());
  if (command === 'key') return console.log(recipeKey());
  if (command === 'stamp' && args.length === 1) return console.log(workStamp({ m68k: resolve(args[0]) }));
  if (command !== 'ensure' || args.length !== 2)
    throw new Error('usage: compiler-store.mjs host | key | stamp M68K_BIN | ensure WORK DIST');
  const [work, dist] = args.map((a) => resolve(a));
  const key = recipeKey();
  const store = cloneStore();
  const run = (script, ...argv) =>
    execFileSync(join(ROOT, 'tools/patchkit', script), argv, { cwd: ROOT, stdio: 'inherit' });
  const { fetchPrebuilt, readPin } = await import('./compiler-release.mjs');
  const how = await ensureCompiler({
    key,
    dist,
    store,
    prebuilt: () => fetchPrebuilt({ key, pin: readPin(), store }),
    build: () => {
      nativeToolchain();
      run('gcc_wasm_build.sh', work);
      run('gcc_wasm_pack.sh', work, dist);
      return readFileSync(join(work, 'recipe.stamp'), 'utf8').split(' ')[0];
    },
  });
  console.log(`compiler-store: ${how} ${key.slice(0, 12)}`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  // no top-level await: compiler-release.mjs imports this module back
  main(process.argv.slice(2)).catch((e) => {
    console.error(`compiler-store: ${e.message}`);
    process.exit(1);
  });
}
