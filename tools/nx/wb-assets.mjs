// The asset build of `mise run wb` (in the background), `wb:assets` and `wb:compiler` (--foreground), the one writer of its state. It builds the named
// groups, `app` then `compiler` by default; a failure of one does not stop the other. The state of a group is out/native/run/wb-assets-<group>.json:
// {"state": "building" | "failed" | "missing", "pid", "started", "child"?}, where pid and started (`LC_ALL=C ps -o lstart=`) name the builder and child the
// running build's process. A group that is ready has no file. The reader is apps/desktop/src-tauri/src/assets.rs.
// In the background the compiler is never built from source. When dist/gcc-wasm or the compiler store (tools/patchkit/compiler-store.mjs) has it, it
// goes first because that takes seconds. Else the pinned release (tools/patchkit/compiler-release.mjs) is downloaded into the store beside the other
// builds, and the compiler goes last. Without a download, a whole older dist/gcc-wasm stays in use and only inputs.bin (the SDK) is written anew from
// it, without Nx, whose target would build the compiler; with no whole dist/gcc-wasm the group is `missing` and the app serves none of its files.
// SIGINT, SIGTERM, SIGHUP and, in the background, the end of the parent (`wb` itself) stop the build.
import { spawn } from 'node:child_process';
import { mkdirSync, openSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { fetchPrebuilt, readPin } from '../patchkit/compiler-release.mjs';
import { cloneStore, recipeKey, sourceBuildNeeded, usable } from '../patchkit/compiler-store.mjs';
import { claimNumbered, readJson, startOf } from '../patchkit/process-claim.mjs';

export const GROUPS = [
  { name: 'app', target: '@digi/desktop:wb-assets-app' },
  { name: 'compiler', target: '@digi/desktop:wb-assets-compiler' },
];
const LOG = 'out/native/run/wb-assets.log';
/** The compiler group while dist/gcc-wasm is an older toolchain that stays: `replaces` goes first, so that a failure leaves none rather than a stale one. */
export const REFRESH_INPUTS = {
  name: 'compiler',
  script: 'tools/patchkit/gcc_wasm_inputs.mjs',
  replaces: 'dist/gcc-wasm-inputs/inputs.bin',
};

/** Make `me` ({pid, started}) the one builder, unless one runs, or the build process of a builder that was killed does. */
export function claimBuild(dir, me, started) {
  const runs = (p) => p !== undefined && started(p.pid) === p.started;
  if (GROUPS.some((g) => runs(readJson(join(dir, `wb-assets-${g.name}.json`))?.child))) return false;
  return claimNumbered(dir, 'wb-assets.claim', me, started);
}

/**
 * What to build, in order. A foreground run builds all. In the background the compiler goes first when no source build is needed for it. Else
 * `download` starts now and the compiler goes last, as `later`: the group itself when the download put it in the store, else REFRESH_INPUTS when
 * dist/gcc-wasm is `usable`, else `missing`. A check or a download that throws counts as no.
 */
export function planAssets(groups, { foreground, sourceBuildNeeded: needed, download, usable: old }) {
  const compiler = groups.find((g) => g.name === 'compiler');
  if (foreground || !compiler) return groups;
  const others = groups.filter((g) => g !== compiler);
  const no = (e) => {
    console.error(e.message);
    return false;
  };
  try {
    if (!needed()) return [compiler, ...others];
  } catch (e) {
    no(e);
  }
  const later = Promise.resolve()
    .then(download)
    .catch(no)
    .then((downloaded) => {
      if (downloaded) return compiler;
      const stays = old();
      console.log(
        `the module compiler of this checkout is not built${stays ? ', the older one stays in use' : ''}: run \`mise run wb:compiler\``,
      );
      return stays ? REFRESH_INPUTS : { name: 'compiler', missing: true };
    });
  return [...others, { name: 'compiler', later }];
}

/**
 * Mark every group as building, then build what `plan` makes of them in order: `run` says whether an entry built, `record` keeps a group's state.
 * Once `stopped`, the groups not built yet are cleared and nothing more runs. Says whether all that ran built.
 */
export async function buildAssets({ run, record, stopped = () => false, groups = GROUPS, plan = (g) => g }) {
  for (const g of groups) record(g.name, 'building');
  const entries = plan(groups);
  let all = true;
  for (const [i, entry] of entries.entries()) {
    let built = false;
    let g = entry;
    try {
      if (entry.later) g = await entry.later;
      if (!stopped() && !g.missing) built = await run(g);
    } catch (e) {
      console.error(e);
    }
    if (stopped()) {
      for (const left of entries.slice(i)) record(left.name, 'ready');
      return false;
    }
    if (g.missing) {
      record(g.name, 'missing');
      continue;
    }
    record(g.name, built ? 'ready' : 'failed');
    all &&= built;
  }
  return all;
}

async function main(args) {
  process.chdir(fileURLToPath(new URL('../..', import.meta.url)));
  const foreground = args.includes('--foreground');
  const names = args.filter((a) => a !== '--foreground');
  const groups = names.length ? GROUPS.filter((g) => names.includes(g.name)) : GROUPS;
  const dir = 'out/native/run';
  mkdirSync(dir, { recursive: true });
  const me = { pid: process.pid, started: startOf(process.pid) };
  if (!claimBuild(dir, me, startOf)) {
    console.log(`assets already building in the background: ${LOG}`);
    if (foreground) process.exitCode = 1;
    return;
  }
  if (!foreground) console.log(`assets building in the background: ${LOG}`);
  const output = foreground ? 'inherit' : openSync(LOG, 'w');
  let child;
  let stopping = false;
  const aborted = new AbortController();
  const stop = () => {
    stopping = true;
    aborted.abort(new Error('the build was stopped'));
    try {
      // the whole process group of the build
      if (child) process.kill(-child.pid, 'SIGTERM');
    } catch {
      // it has ended
    }
  };
  for (const signal of ['SIGINT', 'SIGTERM', 'SIGHUP']) process.on(signal, stop);
  // closing the app sends no signal: `wb` execs into it, so its end is the parent's
  const parent = process.ppid;
  const watch = foreground ? undefined : setInterval(() => process.ppid !== parent && stop(), 1000);
  const write = (group, state) => {
    const file = join(dir, `wb-assets-${group}.json`);
    writeFileSync(`${file}.tmp`, JSON.stringify(state));
    renameSync(`${file}.tmp`, file);
  };
  const clear = (group) => rmSync(join(dir, `wb-assets-${group}.json`), { force: true });
  const built = await buildAssets({
    groups,
    plan: (all) =>
      planAssets(all, {
        foreground,
        sourceBuildNeeded: () => sourceBuildNeeded({ key: recipeKey(), dist: 'dist/gcc-wasm', store: cloneStore() }),
        download: () => {
          const key = recipeKey();
          return fetchPrebuilt({ key, pin: readPin(), store: cloneStore(), signal: aborted.signal });
        },
        usable: () => usable('dist/gcc-wasm'),
      }),
    stopped: () => stopping,
    run: (g) =>
      new Promise((resolve, reject) => {
        if (g.replaces) rmSync(g.replaces, { force: true });
        const [command, argv] = g.script
          ? [process.execPath, [g.script]]
          : ['pnpm', ['nx:pilot', 'run', g.target, '--output-style=stream']];
        child = spawn(command, argv, { stdio: ['ignore', output, output], detached: true });
        child.on('error', reject);
        child.on('close', (code) => {
          child = undefined;
          resolve(code === 0);
        });
        // for a builder that is killed with no chance to stop it
        if (child.pid)
          write(g.name, {
            state: 'building',
            ...me,
            child: { pid: child.pid, started: startOf(child.pid) },
          });
      }),
    record: (group, state) => {
      if (state === 'ready') return clear(group);
      write(group, { state, ...me });
    },
  });
  clearInterval(watch);
  if (foreground && !built) process.exitCode = 1;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) await main(process.argv.slice(2));
