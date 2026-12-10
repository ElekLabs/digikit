// Utility QoS for heavy work that is not the merge gate (docs/TESTING.md "CPU budget of the gate").
//
//   node tools/nx/qos.mjs --gate     exits 0 for the merge-slot holder's lane, else 1 (benchlock's queue priority)
//   node tools/nx/qos.mjs            prints the command prefix (one word per line; nothing when the run stays as it is)
//
// On macOS `taskpolicy -c utility` clamps a process and its children to utility QoS: below the default QoS of the gate, but
// still allowed on the performance cores. (`taskpolicy -b`, background QoS, confines to the efficiency cores and throttles disk
// I/O even when the performance cores sit idle.) It is a no-op elsewhere or without taskpolicy, for the lane that
// holds the merge slot (`<git common dir>/merge-slot.json`, the holder logic of emu-slot.mjs), and below a run that is already
// demoted. DIGI_QOS: unset decides as above, `full` never demotes (a quiet machine), `background` is the marker the prefix sets
// for the children, so a nested launcher wraps nothing twice. taskpolicy replaces its own process (same pid), so the benchlock
// and emu-slot holds that name a pid are unchanged.
import { spawnSync } from 'node:child_process';
import { accessSync, constants } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { laneBranches, mergeHolderBranch } from '../devtools/emu-slot.mjs';

export const QOS_ENV = 'DIGI_QOS';
export const QOS_MARK = 'background';

// Pure decision. `holderBranch`: branch of the merge-slot holder or undefined; `branches`: the lane's branch names.
export function qosPrefix({ platform, env, hasTaskpolicy, holderBranch, branches }) {
  if (platform !== 'darwin' || !hasTaskpolicy) return [];
  if (env[QOS_ENV] === 'full' || env[QOS_ENV] === QOS_MARK) return [];
  if (isGateLane(holderBranch, branches)) return [];
  return ['taskpolicy', '-c', 'utility', 'env', `${QOS_ENV}=${QOS_MARK}`];
}

// Whether the lane holds the merge slot (the one decision; benchlock asks it through `--gate`).
export const isGateLane = (holderBranch, branches) => holderBranch !== undefined && branches.includes(holderBranch);

const onPath = (name, env) =>
  (env.PATH ?? '').split(path.delimiter).some((dir) => {
    try {
      accessSync(path.join(dir, name), constants.X_OK);
      return true;
    } catch {
      return false;
    }
  });

const gitCommonSlots = (cwd) => {
  const common = spawnSync('git', ['-C', cwd, 'rev-parse', '--git-common-dir'], { encoding: 'utf8' });
  return common.status === 0 ? path.join(path.resolve(cwd, common.stdout.trim()), 'emu-slots') : undefined;
};

// Whether the lane `cwd` is the merge-slot holder's.
export function currentIsGate(cwd = process.cwd()) {
  const dir = gitCommonSlots(cwd);
  return dir !== undefined && isGateLane(mergeHolderBranch(dir), laneBranches(cwd));
}

// The prefix for the process's own lane and machine. `cwd` is the lane (a worktree directory).
export function currentQosPrefix(cwd = process.cwd(), env = process.env) {
  if (process.platform !== 'darwin' || env[QOS_ENV] === 'full' || env[QOS_ENV] === QOS_MARK) return [];
  const hasTaskpolicy = onPath('taskpolicy', env);
  const dir = gitCommonSlots(cwd);
  return qosPrefix({
    platform: process.platform,
    env,
    hasTaskpolicy,
    holderBranch: dir && mergeHolderBranch(dir),
    branches: laneBranches(cwd),
  });
}

if (process.argv[1] && fileURLToPath(import.meta.url) === path.resolve(process.argv[1])) {
  if (process.argv[2] === '--gate') process.exit(currentIsGate() ? 0 : 1);
  for (const word of currentQosPrefix()) console.log(word);
}
