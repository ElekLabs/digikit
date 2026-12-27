// The asset build of `mise run wb` (in the background), `wb:assets` and `wb:compiler` (--foreground), the one writer of its state. It builds the named
// groups, `app` then `compiler` by default; a failure of one does not stop the other. The state of a group is out/native/run/wb-assets-<group>.json:
// {"state": "building" | "failed" | "missing", "pid", "started", "child"?}, where pid and started (`LC_ALL=C ps -o lstart=`) name the builder and child the
// running build's process. A group that is ready has no file. The reader is apps/desktop/src-tauri/src/assets.rs.
// In the background the compiler is never built from source: when neither dist/gcc-wasm nor the compiler store (tools/patchkit/compiler-store.mjs) has
// it, the pinned release (tools/patchkit/compiler-release.mjs) is downloaded into the store; without that its group is `missing`. Else it is copied,
// and goes first because that takes seconds.
// SIGINT, SIGTERM, SIGHUP and, in the background, the end of the parent (`wb` itself) stop the build.
import { execFileSync, spawn } from 'node:child_process';
import { linkSync, mkdirSync, openSync, readdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { fetchPrebuilt, readPin } from '../patchkit/compiler-release.mjs';
import { cloneStore, recipeKey, sourceBuildNeeded } from '../patchkit/compiler-store.mjs';

export const GROUPS = [
  { name: 'app', target: '@digi/desktop:wb-assets-app' },
  { name: 'compiler', target: '@digi/desktop:wb-assets-compiler' },
];
const LOG = 'out/native/run/wb-assets.log';
const CLAIM = /^wb-assets\.claim\.(\d+)$/;

/** The start time in `ps -o stat=,lstart=`; none for a zombie, which has ended. */
export function startInPs(out) {
  const m = /^(\S+)\s+(.+)$/.exec(out.trim());
  return m && !m[1].startsWith('Z') ? m[2] : undefined;
}

const readJson = (file) => {
  try {
    return JSON.parse(readFileSync(file, 'utf8'));
  } catch {
    return undefined;
  }
};

/**
 * Make `me` ({pid, started}) the one builder, unless the last claim's process still runs, or the build process of a builder that was killed does. A
 * claim is a new numbered file made with `link`, which only one process can do for a number.
 */
export function claimBuild(dir, me, startOf) {
  const runs = (p) => p !== undefined && startOf(p.pid) === p.started;
  if (GROUPS.some((g) => runs(readJson(join(dir, `wb-assets-${g.name}.json`))?.child))) return false;
  const claims = readdirSync(dir).flatMap((f) => {
    const m = CLAIM.exec(f);
    return m ? [Number(m[1])] : [];
  });
  const last = Math.max(0, ...claims);
  if (last && runs(readJson(join(dir, `wb-assets.claim.${last}`)))) return false;
  const own = join(dir, `wb-assets.claim.tmp-${me.pid}`);
  writeFileSync(own, JSON.stringify(me));
  try {
    linkSync(own, join(dir, `wb-assets.claim.${last + 1}`));
  } catch (e) {
    if (e.code === 'EEXIST') return false;
    throw e;
  } finally {
    rmSync(own, { force: true });
  }
  for (const n of claims) if (n < last) rmSync(join(dir, `wb-assets.claim.${n}`), { force: true });
  return true;
}

/**
 * The groups to build, in order, and the group that stays unbuilt. A foreground run builds all. In the background the compiler is left out when it
 * would have to be built from source: the store lacks it (`sourceBuildNeeded`) and `download` did not put it there. Either may throw: then too. Else
 * it goes first.
 */
export async function planAssets(groups, { foreground, sourceBuildNeeded: needed, download }) {
  const compiler = groups.find((g) => g.name === 'compiler');
  if (foreground || !compiler) return { build: groups, missing: [] };
  const others = groups.filter((g) => g !== compiler);
  let fromSource = true;
  try {
    fromSource = needed() && !(await download());
  } catch (e) {
    console.error(e.message);
  }
  return fromSource ? { build: others, missing: [compiler] } : { build: [compiler, ...others], missing: [] };
}

/**
 * Mark every group as building, then build them in order: `run` says whether a target built, `record` keeps a group's state. Once `stopped`, the
 * groups not built yet are cleared and nothing more runs. Says whether all built.
 */
export async function buildAssets({ run, record, stopped = () => false, groups = GROUPS }) {
  for (const g of groups) record(g.name, 'building');
  let all = true;
  for (const [i, g] of groups.entries()) {
    let built = false;
    try {
      if (!stopped()) built = await run(g.target, g.name);
    } catch (e) {
      console.error(e);
    }
    if (stopped()) {
      for (const left of groups.slice(i)) record(left.name, 'ready');
      return false;
    }
    record(g.name, built ? 'ready' : 'failed');
    all &&= built;
  }
  return all;
}

const startOf = (pid) => {
  try {
    const env = { ...process.env, LC_ALL: 'C' };
    return startInPs(execFileSync('ps', ['-o', 'stat=,lstart=', '-p', String(pid)], { env, encoding: 'utf8' }));
  } catch {
    return undefined;
  }
};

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
  // a download takes a while: the app must not call the compiler absent meanwhile
  if (!foreground && groups.some((g) => g.name === 'compiler')) write('compiler', { state: 'building', ...me });
  const { build, missing } = await planAssets(groups, {
    foreground,
    sourceBuildNeeded: () => sourceBuildNeeded({ key: recipeKey(), dist: 'dist/gcc-wasm', store: cloneStore() }),
    download: () => {
      const key = recipeKey();
      return fetchPrebuilt({ key, pin: readPin(), store: cloneStore(), signal: aborted.signal });
    },
  });
  for (const g of missing) {
    if (aborted.signal.aborted) {
      clear(g.name);
      continue;
    }
    write(g.name, { state: 'missing', ...me });
    console.log(`the module compiler is not built: run \`mise run wb:compiler\``);
  }
  const built = await buildAssets({
    groups: build,
    stopped: () => stopping,
    run: (target, group) =>
      new Promise((resolve, reject) => {
        child = spawn('pnpm', ['nx:pilot', 'run', target, '--output-style=stream'], {
          stdio: ['ignore', output, output],
          detached: true,
        });
        child.on('error', reject);
        child.on('close', (code) => {
          child = undefined;
          resolve(code === 0);
        });
        // for a builder that is killed with no chance to stop it
        if (child.pid)
          write(group, {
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
