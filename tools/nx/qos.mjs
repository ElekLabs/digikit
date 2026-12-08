// Background QoS for heavy work that is not the merge gate (docs/TESTING.md "CPU budget of the gate").
//
//   node tools/nx/qos.mjs            prints the command prefix (one word per line; nothing when the run stays as it is)
//
// On macOS `taskpolicy -b` puts a process and its children at background QoS: the scheduler uses the efficiency cores of Apple
// Silicon, so the performance cores stay with the merge gate. It is a no-op elsewhere or without taskpolicy, for the lane that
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
  if (holderBranch !== undefined && branches.includes(holderBranch)) return [];
  return ['taskpolicy', '-b', 'env', `${QOS_ENV}=${QOS_MARK}`];
}

const onPath = (name, env) =>
  (env.PATH ?? '').split(path.delimiter).some((dir) => {
    try {
      accessSync(path.join(dir, name), constants.X_OK);
      return true;
    } catch {
      return false;
    }
  });

// The prefix for the process's own lane and machine. `cwd` is the lane (a worktree directory).
export function currentQosPrefix(cwd = process.cwd(), env = process.env) {
  if (process.platform !== 'darwin' || env[QOS_ENV] === 'full' || env[QOS_ENV] === QOS_MARK) return [];
  const hasTaskpolicy = onPath('taskpolicy', env);
  const common = spawnSync('git', ['-C', cwd, 'rev-parse', '--git-common-dir'], { encoding: 'utf8' });
  const dir = common.status === 0 ? path.join(path.resolve(cwd, common.stdout.trim()), 'emu-slots') : undefined;
  return qosPrefix({
    platform: process.platform,
    env,
    hasTaskpolicy,
    holderBranch: dir && mergeHolderBranch(dir),
    branches: laneBranches(cwd),
  });
}

if (process.argv[1] && fileURLToPath(import.meta.url) === path.resolve(process.argv[1])) {
  for (const word of currentQosPrefix()) console.log(word);
}
