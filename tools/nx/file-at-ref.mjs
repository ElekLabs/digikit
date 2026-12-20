// A committed file's text at a git ref, for the gate's comparisons with the base (gate-context.mjs, test-subset.mjs).
import { spawnSync } from 'node:child_process';

// No committed object comes near this; the default (1 MiB) fails on the larger core objects.
const MAX_BUFFER = 1 << 30;
const ABSENT = /exists on disk, but not in|does not exist in/;

/** Runs `git show` for `ref:file`; the result has spawnSync's `status`, `stdout`, `stderr` and `error`. */
const gitShow = (root, ref, file) =>
  spawnSync('git', ['show', `${ref}:${file}`], {
    cwd: root,
    encoding: 'utf8',
    maxBuffer: MAX_BUFFER,
    env: { ...process.env, LC_ALL: 'C' },
  });

/** The file's text at `ref`, or undefined when the path is not there. Any other git failure throws with git's stderr.
 * `show` is the effect: a test passes the result git would give. */
export const fileAtRef = (root, ref, file, show = gitShow) => {
  const done = show(root, ref, file);
  if (done.status === 0) return done.stdout;
  const stderr = done.stderr ?? '';
  if (done.status !== null && ABSENT.test(stderr)) return undefined;
  throw new Error(`git show ${ref}:${file} failed: ${done.error?.message ?? stderr.trim()}`);
};

/** A git ref as a `Source` of packages/runtime-abi: `files(dir)` lists the committed paths under `dir`, `read` is `fileAtRef`. */
export const gitSource = (root, ref) => ({
  label: ref,
  files: (dir) => {
    const done = spawnSync('git', ['ls-tree', '-r', '--name-only', ref, dir], { cwd: root, encoding: 'utf8' });
    if (done.status !== 0) throw new Error(`git ls-tree ${ref} failed: ${done.stderr.trim()}`);
    return done.stdout.split('\n').filter(Boolean);
  },
  read: (file) => fileAtRef(root, ref, file),
});
