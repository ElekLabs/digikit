// The store of trained profiles, shared by every worktree of the clone: `<git common dir>/pgo-profiles/<device>/<triple>/`.
//   profiles/<sha>.profdata   merged profile, named by its content
//   by-key/<key>.json         the record of the training for one key (`trained_at`, `components`, `profdata.path`)
//   manifest.json             the record of the last main-tree training (a fallback for records without `trained_at`)
//   current.profdata          link to the newest usable profile
// DIGI_PGO_PROFILE_STORE moves the root (tests only).
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, readdirSync, realpathSync, renameSync, statSync, symlinkSync, unlinkSync } from 'node:fs';
import { basename, join, relative } from 'node:path';
import { ROOT, TRIPLE } from './env.mjs';

const readJson = (path) => {
  try {
    return JSON.parse(readFileSync(path, 'utf8'));
  } catch {
    return undefined;
  }
};

export const storeRoot = (env = process.env) => {
  if (env.DIGI_PGO_PROFILE_STORE) return env.DIGI_PGO_PROFILE_STORE;
  const done = spawnSync('git', ['rev-parse', '--path-format=absolute', '--git-common-dir'], { cwd: ROOT, encoding: 'utf8' });
  if (done.status !== 0) throw new Error('pgo: not inside a git checkout');
  return join(done.stdout.trim(), 'pgo-profiles');
};

export const storeDir = (device, env = process.env) => join(storeRoot(env), device, TRIPLE);
const byKeyDir = (device, env) => join(storeDir(device, env), 'by-key');

const entries = (dir) => {
  try {
    return readdirSync(dir).sort();
  } catch {
    return [];
  }
};

/** The manifest's profile file: the same name in the store when it is there (a record may name a path of an older location), else the recorded path. */
export const profdataPath = (record, device, env = process.env) => {
  const recorded = String(record.profdata.path);
  const local = join(storeDir(device, env), 'profiles', basename(recorded));
  return existsSync(local) && statSync(local).isFile() ? local : recorded;
};

const isFile = (path) => {
  try {
    return statSync(path).isFile();
  } catch {
    return false;
  }
};

const trainedAt = (record) => (typeof record?.trained_at === 'number' ? record.trained_at : 0);

/** The record of the profile trained for exactly `key`, or undefined. */
export const readByKey = (device, key, env = process.env) => readJson(join(byKeyDir(device, env), `${key}.json`));

/** The newest stored record of a device: the by-key record with the latest training time, or the shared manifest.json when no by-key record is newer.
 * Records from before the time was recorded count as oldest. Undefined only when the device has no profile at all. */
export const newestRecord = (device, env = process.env) => {
  let manifest;
  let manifestTime = 0;
  const manifestFile = join(storeDir(device, env), 'manifest.json');
  manifest = readJson(manifestFile);
  if (manifest) {
    try {
      manifestTime = trainedAt(manifest) || statSync(manifestFile).mtimeMs / 1000;
    } catch {}
  }
  let newest;
  for (const name of entries(byKeyDir(device, env))) {
    if (!name.endsWith('.json')) continue;
    const file = join(byKeyDir(device, env), name);
    try {
      const record = JSON.parse(readFileSync(file, 'utf8'));
      if (!isFile(profdataPath(record, device, env))) continue;
      const rank = [trainedAt(record), statSync(file).mtimeMs / 1000];
      if (!newest || rank[0] > newest.rank[0] || (rank[0] === newest.rank[0] && rank[1] > newest.rank[1])) newest = { rank, record };
    } catch {}
  }
  if (!manifest) return newest?.record;
  return newest && newest.rank[0] > manifestTime ? newest.record : manifest;
};

/** Point `current.profdata` at `profile` (relative when it lies in the device's store directory), or remove the link without one. Atomic. */
export const linkCurrent = (device, profile, env = process.env) => {
  const dir = storeDir(device, env);
  const link = join(dir, 'current.profdata');
  if (!profile || !existsSync(profile)) {
    try {
      unlinkSync(link);
    } catch {}
    return undefined;
  }
  let target = realpathSync(profile);
  const base = realpathSync(dir);
  if (target.startsWith(base + '/')) target = relative(base, target);
  mkdirSync(dir, { recursive: true });
  const tmp = `${link}.${process.pid}.tmp`;
  try {
    unlinkSync(tmp);
  } catch {}
  symlinkSync(target, tmp);
  renameSync(tmp, link);
  return { link, target };
};
