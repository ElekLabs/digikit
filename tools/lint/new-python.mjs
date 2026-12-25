// The rule against new Python tools (docs/plans/typescript-tooling.md): developer tools are TypeScript or Rust, and Python stays for reverse
// engineering and firmware analysis. The Python that is still in tools/ moves when it is next changed, so the set only shrinks. Part of the
// `arch-rules` run (arch-rules.mjs).
import { execFileSync } from 'node:child_process';

/** The folders of tools/ where Python is at home. */
const ANALYSIS = ['tools/coldfire/', 'tools/sharc_dev/', 'tools/firmware/'];

/** The problems of `files`, the files added since the merge-base (a moved file is not an added one). */
export const newPythonProblems = (files) =>
  files
    .filter((f) => f.startsWith('tools/') && f.endsWith('.py') && !ANALYSIS.some((dir) => f.startsWith(dir)))
    .map(
      (f) =>
        `${f}: a new Python tool; write it in TypeScript or Rust (docs/plans/typescript-tooling.md). Reverse engineering and firmware analysis belong in ${ANALYSIS.join(', ')}`,
    );

/** The tracked files that `root` has and the merge-base with origin/main has not; git finds the moved ones. */
export const addedSince = (root, upstream = 'origin/main') => {
  const git = (...args) => execFileSync('git', args, { cwd: root, encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 });
  const base = git('merge-base', 'HEAD', upstream).trim();
  return git('diff', '--name-only', '--find-renames', '--diff-filter=A', base).split('\n').filter(Boolean);
};
