// A claim of one job by one process, without a release: it holds for as long as its process runs. Used by the asset build (tools/nx/wb-assets.mjs) and
// by the source build of the module compiler (compiler-store.mjs).
import { execFileSync } from 'node:child_process';
import { linkSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

/** The start time in `ps -o stat=,lstart=`; none for a zombie, which has ended. */
export function startInPs(out) {
  const m = /^(\S+)\s+(.+)$/.exec(out.trim());
  return m && !m[1].startsWith('Z') ? m[2] : undefined;
}

/** When the process started; none when it does not run. */
export function startOf(pid) {
  try {
    const env = { ...process.env, LC_ALL: 'C' };
    return startInPs(execFileSync('ps', ['-o', 'stat=,lstart=', '-p', String(pid)], { env, encoding: 'utf8' }));
  } catch {
    return undefined;
  }
}

export const readJson = (file) => {
  try {
    return JSON.parse(readFileSync(file, 'utf8'));
  } catch {
    return undefined;
  }
};

/**
 * Make `me` ({pid, started}) the holder of the claim `name` in `dir`, unless the process of the last claim still runs. A claim is a new numbered file
 * `<name>.<n>` made with `link`, which only one process can do for a number.
 */
export function claimNumbered(dir, name, me, started = startOf) {
  const claims = readdirSync(dir).flatMap((f) => {
    const n = f.startsWith(`${name}.`) ? f.slice(name.length + 1) : '';
    return /^\d+$/.test(n) ? [Number(n)] : [];
  });
  const last = Math.max(0, ...claims);
  const held = last && readJson(join(dir, `${name}.${last}`));
  if (held && started(held.pid) === held.started) return false;
  const own = join(dir, `${name}.tmp-${me.pid}`);
  writeFileSync(own, JSON.stringify(me));
  try {
    linkSync(own, join(dir, `${name}.${last + 1}`));
  } catch (e) {
    if (e.code === 'EEXIST') return false;
    throw e;
  } finally {
    rmSync(own, { force: true });
  }
  for (const n of claims) if (n < last) rmSync(join(dir, `${name}.${n}`), { force: true });
  return true;
}
