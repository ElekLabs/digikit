// The runtime-abi class of the change under selection (packages/runtime-abi `checkAbi`), read once per gate run and handed to the
// area and ownership rules. The class only narrows: a classifier that cannot decide (an error) returns `{ error }`, and every
// rule then keeps today's wide selection and says why.
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { checkAbi } from '../../packages/runtime-abi/src/index.ts';
import { gitSource } from './file-at-ref.mjs';

/** The working tree as a source: the files git lists (tracked and untracked, not ignored) that exist. */
const treeSource = (root) => ({
  label: 'the working tree',
  files: (dir) =>
    spawnSync('git', ['ls-files', '--cached', '--others', '--exclude-standard', dir], { cwd: root, encoding: 'utf8' })
      .stdout.split('\n')
      .filter((f) => f && existsSync(resolve(root, f))),
  read: (file) => (existsSync(resolve(root, file)) ? readFileSync(resolve(root, file), 'utf8') : undefined),
});

/** `{ runtime, services }` (classes by name, 'none' | 'additive' | 'breaking') of base..head, or `{ error }`. `head`: a ref, or
 * undefined for the working tree (the iterating run, which also sees uncommitted changes). */
export const abiClasses = (root, base, head) => {
  try {
    const done = checkAbi(gitSource(root, base), head ? gitSource(root, head) : treeSource(root));
    return {
      runtime: done.runtime.class,
      services: Object.fromEntries(Object.entries(done.services).map(([name, c]) => [name, c.class])),
      reasons: done.runtime.reasons,
    };
  } catch (error) {
    return { error: String(error.message ?? error) };
  }
};

/** A lazy, memoized `abiClasses`: the gate pays for the classifier only when a rule asks. */
export const lazyAbi = (root, base, head) => {
  let value;
  return () => (value ??= abiClasses(root, base, head));
};

/** Whether `abi` (an `abiClasses` result) leaves a rule narrow: the class is none or additive. `class` undefined: the classifier failed. */
export const narrow = (cls) => cls === 'none' || cls === 'additive';
