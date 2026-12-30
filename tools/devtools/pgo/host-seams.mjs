// The effects of the PGO objects on this machine, built once and handed to each of them: the repository root, node:fs, a synchronous command runner
// (git, cargo, short reads) and the tree digests with their cache. A plain record of collaborators, no behaviour.
import { spawnSync } from 'node:child_process';
import { join } from 'node:path';
import { ROOT } from '../../nx/rust-env.mjs';
import { NodeFileSystem } from './node-file-system.mjs';
import { TreeDigest } from './tree-digest.mjs';

/**
 * @param {{ root?: string, deadlineMs?: number }} [options] `deadlineMs` bounds all the commands together, counted from this call: a hung cargo, or a
 *   read that takes too long over several commands, ends with an error
 * @returns {{ root: string, files: NodeFileSystem, digests: TreeDigest, run: (argv: string[]) => { status: number | null, stdout: string } }}
 */
export const hostSeams = ({ root = ROOT, deadlineMs } = {}) => {
  const end = deadlineMs === undefined ? undefined : Date.now() + deadlineMs;
  const files = new NodeFileSystem();
  return {
    root,
    files,
    digests: new TreeDigest({ files, cachePath: join(root, 'out', 'native', 'pgo', 'hash-cache.json') }),
    run: (argv) => {
      const timeout = end === undefined ? undefined : end - Date.now();
      if (timeout !== undefined && timeout <= 0) throw new Error(`timed out after ${deadlineMs} ms (${argv[0]})`);
      return {
        ...spawnSync(argv[0], argv.slice(1), { cwd: root, encoding: 'utf8', maxBuffer: 1 << 30, timeout }),
        timeoutMs: timeout,
      };
    },
  };
};
