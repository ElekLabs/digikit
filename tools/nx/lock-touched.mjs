// What a change of Cargo.lock or of the root Cargo.toml touches, for `nx affected`. No target lists these two files as an input any more (each hashes
// the slice of them its packages see, tools/nx/cargo-lock-slice.mjs), and `affected` maps changed files to projects by file inputs only, so a lock edit
// would select nothing. `diffArgs` is the one place that turns such a diff into an explicit `--files` list (gate.mjs `baseArgs`, test-subset.mjs `explainOf`).
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parse } from 'smol-toml';
import { sliceOf } from './cargo-lock-slice.mjs';
import { packageSlice } from './package-slice.mjs';
import { workspaceMembers } from './cargo-members.mjs';
import { fileAtRef } from './file-at-ref.mjs';

const ROOT_FILES = ['Cargo.lock', 'Cargo.toml'];
// The lint and format targets read the root package.json through its slice (package-slice.mjs), no file input; this file is one they list.
const LINT_CONFIG = '.oxlintrc.json';

const git = (root, ...args) => {
  const done = spawnSync('git', args, { cwd: root, encoding: 'utf8', maxBuffer: 1 << 28 });
  if (done.status !== 0) throw new Error(`git ${args.join(' ')} failed:\n${done.stderr}`);
  return done.stdout.split('\n').filter(Boolean);
};

/** The files changed since `base` as `nx affected --base` sees them (test-subset.mjs `changedFiles`, here for the launcher), and the commit they are read at. */
const changed = (root, base, head) => {
  const mergeBase = git(root, 'merge-base', base, head ?? 'HEAD').at(0);
  const tracked = git(root, 'diff', '--name-only', mergeBase ?? base, ...(head ? [head] : []));
  const loose = head ? [] : git(root, 'ls-files', '--others', '--exclude-standard');
  return { files: [...new Set([...tracked, ...loose])], from: mergeBase ?? base };
};

/**
 * The member folders of the crates whose slice of the lock and the root manifest differs between `texts.before` and `texts.after`.
 * @param {{ before: (file: string) => string | undefined, after: (file: string) => string | undefined }} texts a file's text on each side
 * @param {string[]} members the member folders (of the head)
 */
export const touchedCrates = (texts, members) => {
  const side = (read) => {
    const files = {};
    for (const dir of members) {
      const text = read(`${dir}/Cargo.toml`);
      if (text !== undefined) files[dir] = text;
    }
    return { lock: read('Cargo.lock') ?? '', root: read('Cargo.toml') ?? '', members: files };
  };
  const before = side(texts.before);
  const after = side(texts.after);
  const nameOf = (text) => {
    try {
      return /** @type {any} */ (parse(text)).package?.name;
    } catch {
      return undefined;
    }
  };
  return members.flatMap((dir) => {
    const name = nameOf(after.members[dir] ?? '');
    if (name === undefined) return [dir]; // unreadable: touched
    return sliceOf(before, [name]) === sliceOf(after, [name]) ? [] : [dir];
  });
};

/**
 * The `nx affected` arguments for a diff of `base` to `head` (the working tree when `head` is unset). Nx maps changed files to projects by the file
 * inputs of their targets; a diff that holds Cargo.lock or the root Cargo.toml reaches no project that way, so it becomes an explicit `--files` list: the
 * changed files and every tracked file of each crate whose slice moved. A file of a crate is an input of exactly the projects that read that crate, which
 * is the set the project's slice (`cargo-lock-slice.mjs --project`) covers. Any other diff keeps `--base` and `--head`.
 */
export const diffArgs = (base, head, root) => {
  const plain = ['--base', base, ...(head ? ['--head', head] : [])];
  let diff;
  try {
    diff = changed(root, base, head);
  } catch {
    return plain; // Nx reports a bad base itself
  }
  const cargo = diff.files.some((f) => ROOT_FILES.includes(f));
  const manifest = diff.files.includes('package.json');
  if (!cargo && !manifest) return plain;
  const before = (file) => fileAtRef(root, diff.from, file);
  const after = head
    ? (file) => fileAtRef(root, head, file)
    : (file) => (existsSync(join(root, file)) ? readFileSync(join(root, file), 'utf8') : undefined);
  const moved = manifest && packageSlice(before('package.json') ?? '') !== packageSlice(after('package.json') ?? '');
  if (!cargo && !moved) return plain;
  const dirs = cargo ? touchedCrates({ before, after }, workspaceMembers(root)) : [];
  const crateFiles = dirs.length ? git(root, 'ls-files', '--', ...dirs) : [];
  return ['--files', ...new Set([...diff.files, ...crateFiles, ...(moved ? [LINT_CONFIG] : [])])];
};

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url))
  console.log(diffArgs(process.argv[2], process.argv[3], process.cwd()).join('\n'));
