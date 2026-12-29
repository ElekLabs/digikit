// The rule against new Python tools (docs/plans/typescript-tooling.md): developer tools are TypeScript or Rust, and Python stays for reverse
// engineering and firmware analysis. The Python that is still in tools/ moves when it is next changed, so the set only shrinks. Part of the
// `arch-rules` run (arch-rules.mjs).
import { execFileSync } from 'node:child_process';

/** The folders of tools/ where Python is at home. */
const ANALYSIS = ['tools/coldfire/', 'tools/sharc_dev/', 'tools/firmware/'];

const isDeveloperTool = (f) =>
  f.startsWith('tools/') && f.endsWith('.py') && !ANALYSIS.some((dir) => f.startsWith(dir));

/** The problems of `files`, [path, path before] pairs: the path before is undefined for a new file. A tool that only moved is no new one. */
export const newPythonProblems = (files) =>
  files
    .filter(([now, before]) => isDeveloperTool(now) && !(before && isDeveloperTool(before)))
    .map(
      ([now]) =>
        `${now}: a new Python tool; write it in TypeScript or Rust (docs/plans/typescript-tooling.md). Reverse engineering and firmware analysis belong in ${ANALYSIS.join(', ')}`,
    );

/**
 * The files that `root` has and the merge-base with origin/main has not, as pairs for `newPythonProblems`; git finds the moved ones. Untracked
 * files count: the Nx key of the check has them, so a pass without them would be kept when they are committed.
 */
export const addedSince = (root, upstream = 'origin/main') => {
  const git = (...args) => execFileSync('git', args, { cwd: root, encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 });
  const lines = (text) => text.split('\n').filter(Boolean);
  const base = git('merge-base', 'HEAD', upstream).trim();
  const tracked = lines(git('diff', '--name-status', '--find-renames', '--diff-filter=AR', base)).map((l) => {
    const [status, first, second] = l.split('\t');
    return status === 'A' ? [first] : [second, first];
  });
  return [...tracked, ...lines(git('ls-files', '--others', '--exclude-standard', '--', 'tools')).map((f) => [f])];
};
