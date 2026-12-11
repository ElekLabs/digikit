// Merge-gate lane decision (docs/TESTING.md "CPU budget of the gate").
//
//   node tools/nx/qos.mjs --gate     exits 0 for the merge-slot holder's lane, else 1 (benchlock's queue priority)
//
// No QoS clamp: macOS `taskpolicy -c utility` and `-b` (background) both confine work to the efficiency cores in practice, so
// heavy runs stay at default QoS. Priority comes from `nice` (tools/nx/nx.mjs) and benchlock's reserved slot and queue order.
import { spawnSync } from 'node:child_process';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { laneBranches, mergeHolderBranch } from '../devtools/emu-slot.mjs';

// Whether the lane holds the merge slot (the one decision; benchlock asks it through `--gate`).
export const isGateLane = (holderBranch, branches) => holderBranch !== undefined && branches.includes(holderBranch);

const gitCommonSlots = (cwd) => {
  const common = spawnSync('git', ['-C', cwd, 'rev-parse', '--git-common-dir'], { encoding: 'utf8' });
  return common.status === 0 ? path.join(path.resolve(cwd, common.stdout.trim()), 'emu-slots') : undefined;
};

// Whether the lane `cwd` is the merge-slot holder's.
export function currentIsGate(cwd = process.cwd()) {
  const dir = gitCommonSlots(cwd);
  return dir !== undefined && isGateLane(mergeHolderBranch(dir), laneBranches(cwd));
}

if (process.argv[1] && fileURLToPath(import.meta.url) === path.resolve(process.argv[1])) {
  process.exit(currentIsGate() ? 0 : 1);
}
