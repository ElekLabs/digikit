// What a change of Cargo.lock or of the root Cargo.toml touches, for `nx affected`. No target lists these two files as an input any more (each hashes
// the slice of them its packages see, tools/nx/cargo-lock-slice.mjs), and `affected` maps changed files to projects by file inputs only, so a lock edit
// would select nothing. `lockAwareArgs` (the one place; tools/nx/nx.mjs applies it to every `affected` run) turns a diff that changes one of the two
// files into an explicit `--files` list: the changed files plus the Cargo.toml of every workspace crate whose slice differs between the base and the head.
// That file is an input of the crate's project and, through `^production`, of the projects that depend on it.
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { parse } from 'smol-toml';
import { sliceOf } from './cargo-lock-slice.mjs';
import { workspaceMembers } from './cargo-members.mjs';
import { fileAtRef } from './file-at-ref.mjs';

const ROOT_FILES = ['Cargo.lock', 'Cargo.toml'];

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
 * The member manifests (`dir/Cargo.toml`) of the crates whose slice of the lock and the root manifest differs between `texts.before` and `texts.after`.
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
    if (name === undefined) return [`${dir}/Cargo.toml`]; // unreadable: touched
    return sliceOf(before, [name]) === sliceOf(after, [name]) ? [] : [`${dir}/Cargo.toml`];
  });
};

/** `affected` arguments with a Cargo.lock or root Cargo.toml change spelled out as touched crates; the arguments as they were when the diff holds neither. */
export const lockAwareArgs = (args, root) => {
  if (args[0] !== 'affected' || args.includes('--files')) return args;
  const value = (name) => {
    const at = args.findIndex((a) => a === name || a.startsWith(`${name}=`));
    if (at < 0) return undefined;
    return args[at].includes('=') ? args[at].slice(name.length + 1) : args[at + 1];
  };
  const base = value('--base');
  if (!base) return args;
  const head = value('--head');
  let diff;
  try {
    diff = changed(root, base, head);
  } catch {
    return args; // Nx reports a bad base itself
  }
  if (!diff.files.some((f) => ROOT_FILES.includes(f))) return args;
  const members = workspaceMembers(root);
  const after = head
    ? (file) => fileAtRef(root, head, file)
    : (file) => (existsSync(join(root, file)) ? readFileSync(join(root, file), 'utf8') : undefined);
  const touched = touchedCrates({ before: (file) => fileAtRef(root, diff.from, file), after }, members);
  const rest = [];
  for (let i = 0; i < args.length; i++) {
    if (['--base', '--head'].includes(args[i])) i++;
    else if (!/^--(base|head)=/.test(args[i])) rest.push(args[i]);
  }
  return [...rest, '--files', ...new Set([...diff.files, ...touched])];
};
