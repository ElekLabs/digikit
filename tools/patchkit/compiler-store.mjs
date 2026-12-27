#!/usr/bin/env node
// The compiler store: every built WebAssembly module toolchain of the clone, `<git common dir>/compiler-store/<recipe key>/`, shared by all
// worktrees. The recipe key is what a build is made from (the recipe files and the pins), the same on every host, so a toolchain is reused until
// that changes, whatever the Nx key does, and one that CI built serves every checkout (compiler-release.mjs). An entry appears by one rename of a
// verified copy, and is verified again each time it is used: a damaged one is discarded, so that the next source serves and can publish it again.
// `toolchain.json` covers the tools only (its sha256 keys the app's module cache), so libgcc and the headers have their own record, CONTENTS_FILE,
// written when a toolchain is first copied or built here; one without it (packed before) passes on the other checks and gets the record then.
//   compiler-store.mjs host               the host kind of the build (the wasi-sdk pins are per host)
//   compiler-store.mjs key                the recipe key
//   compiler-store.mjs stamp M68K_BIN     the stamp of a work folder: the recipe key, then what this host builds it with (gcc_wasm_build.sh)
//   compiler-store.mjs ensure WORK DIST   DIST carries this key: from itself, else from the store, else from the pinned release, else built from
//                                         source in WORK, by one process at a time
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { claimNumbered, startOf } from './process-claim.mjs';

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
/** The file of a packed toolchain that records the hash of its libgcc and headers. */
export const CONTENTS_FILE = 'contents.sha256';
const LIBGCC = 'libgcc-cf54418.a';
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

/** The hash of libgcc and of every header, by name and content. */
function contentsOf(folder) {
  const headers = readdirSync(join(folder, 'include'), { recursive: true, withFileTypes: true })
    .filter((e) => e.isFile())
    .map((e) => relative(folder, join(e.parentPath, e.name)));
  const files = [LIBGCC, ...headers.toSorted()];
  return sha256(files.map((f) => `${f} ${sha256(readFileSync(join(folder, f)))}`).join('\n'));
}

/** Whether `folder` is a whole packed toolchain of any recipe: an interrupted copy or cache replay is none. */
export function usable(folder) {
  try {
    const { sha256: tools } = JSON.parse(readFileSync(join(folder, 'toolchain.json'), 'utf8'));
    if (sha256(...TOOLS.map((t) => readFileSync(join(folder, `${t}.wasm`)))) !== tools) return false;
    const contents = contentsOf(folder);
    const record = join(folder, CONTENTS_FILE);
    return !existsSync(record) || readFileSync(record, 'utf8').trim() === contents;
  } catch {
    return false;
  }
}

/** Whether `folder` is a whole packed toolchain of `key`. */
export function carries(folder, key) {
  try {
    return readFileSync(join(folder, KEY_FILE), 'utf8').trim() === key && usable(folder);
  } catch {
    return false;
  }
}

/** Record the contents of a toolchain that has no record yet. */
function seal(folder) {
  const record = join(folder, CONTENTS_FILE);
  if (existsSync(record)) return;
  writeFileSync(`${record}.tmp-${process.pid}`, `${contentsOf(folder)}\n`);
  renameSync(`${record}.tmp-${process.pid}`, record);
}

/** A verified copy of `from`, a toolchain of `key`, at `tmp`. */
function stage(from, tmp, key) {
  rmSync(tmp, { recursive: true, force: true });
  mkdirSync(dirname(tmp), { recursive: true });
  cpSync(from, tmp, { recursive: true });
  if (!carries(tmp, key)) throw new Error(`${from} is not a whole toolchain of recipe ${key}`);
  seal(tmp);
}

export class CompilerStore {
  #dir;

  constructor(dir) {
    this.#dir = dir;
  }

  /** Whether the store has a whole toolchain of `key`; a damaged entry is discarded. */
  has(key) {
    const entry = join(this.#dir, key);
    if (!existsSync(entry)) return false;
    if (carries(entry, key)) {
      seal(entry);
      return true;
    }
    console.error(`compiler-store: discarding the damaged entry ${entry}`);
    const bad = `${entry}.bad-${process.pid}`;
    renameSync(entry, bad);
    rmSync(bad, { recursive: true, force: true });
    return false;
  }

  /** Keep the toolchain in `from` as the entry of `key`; a whole entry that is there stays. */
  publish(key, from) {
    if (this.has(key)) return;
    const entry = join(this.#dir, key);
    const tmp = `${entry}.tmp-${process.pid}`;
    try {
      stage(from, tmp, key);
      renameSync(tmp, entry);
    } catch (e) {
      // another process published it meanwhile
      if (!this.has(key)) throw e;
    } finally {
      rmSync(tmp, { recursive: true, force: true });
    }
  }

  /** Replace `to` with the entry of `key`; a failure leaves `to` as it was. */
  restore(key, to) {
    const tmp = `${to}.tmp-${process.pid}`;
    const old = `${to}.old-${process.pid}`;
    try {
      stage(join(this.#dir, key), tmp, key);
      const had = existsSync(to);
      if (had) renameSync(to, old);
      try {
        renameSync(tmp, to);
      } catch (e) {
        if (had) renameSync(old, to);
        throw e;
      }
      rmSync(old, { recursive: true, force: true });
    } finally {
      rmSync(tmp, { recursive: true, force: true });
    }
  }
}

/** Whether only a download or a build from source (hours) gives `dist` the toolchain of `key`. */
export const sourceBuildNeeded = ({ key, dist, store }) => !carries(dist, key) && !store.has(key);

/**
 * Make `dist` the toolchain of `key`. `prebuilt()` puts a downloaded one into the store and says whether it did. `build()` builds and packs it from
 * source into `dist` and says which key the build used; `lock()` says whether this process may, and it holds until the process ends.
 * @returns {Promise<'current' | 'restored' | 'downloaded' | 'built'>}
 */
export async function ensureCompiler({ key, dist, store, prebuilt, build, lock }) {
  if (carries(dist, key)) {
    seal(dist);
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
  if (!lock()) throw new Error('another build of the module compiler runs: wait for it to end, then run this again');
  // a build that just ended may have published it
  if (store.has(key)) {
    store.restore(key, dist);
    return 'restored';
  }
  const made = build();
  writeFileSync(join(dist, KEY_FILE), `${made}\n`);
  seal(dist);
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
    lock: () => {
      mkdirSync(work, { recursive: true });
      return claimNumbered(work, 'ensure.claim', { pid: process.pid, started: startOf(process.pid) });
    },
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
