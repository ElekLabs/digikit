// Paths as Python's pathlib and posixpath give them, where node:path differs: pathlib keeps `..`, and `realpath` resolves a path
// that does not exist.
import { lstatSync, readlinkSync, statSync } from 'node:fs';

const rootOf = (text) => (!text.startsWith('/') ? '' : text.startsWith('//') && text[2] !== '/' ? '//' : '/');
const partsOf = (text) => text.split('/').filter((part) => part !== '' && part !== '.');

/** `str(PurePosixPath(text))`. */
export const purePath = (text) => rootOf(text) + partsOf(text).join('/') || '.';

const join = (base, other) =>
  other.startsWith('/') ? other : base === '' || base.endsWith('/') ? base + other : `${base}/${other}`;

/** `base / other`. */
export const joinPath = (base, other) => purePath(join(base, other));

/** `PurePosixPath(path).parent`. */
export const parentPath = (path) => {
  const parts = partsOf(path);
  return parts.length ? rootOf(path) + parts.slice(0, -1).join('/') || '.' : path;
};

/** `path` and its parents, nearest first. */
export function ancestors(path) {
  const found = [path];
  for (let at = path; parentPath(at) !== at;) found.push((at = parentPath(at)));
  return found;
}

const ABSENT = new Set(['ENOENT', 'ENOTDIR', 'EBADF', 'ELOOP']);
// Python cannot pass these to the system at all
/** @param {string} path */
const unencodable = (path) => path.includes('\0') || !path.isWellFormed();

function kind(path) {
  if (unencodable(path)) return null;
  try {
    return statSync(path);
  } catch (error) {
    if (ABSENT.has(error.code)) return null;
    throw error; // e.g. a name that is too long, as Path.is_dir raises
  }
}
/** `Path.is_dir` and `Path.is_file`. */
export const isDirectory = (path) => kind(path)?.isDirectory() ?? false;
export const isFile = (path) => kind(path)?.isFile() ?? false;

function normalise(path) {
  const root = rootOf(path);
  const parts = [];
  for (const part of partsOf(path.slice(root.length))) {
    if (part !== '..' || (!root && !parts.length) || parts.at(-1) === '..') parts.push(part);
    else parts.pop();
  }
  return root + parts.join('/') || '.';
}

function splitLast(path) {
  const cut = path.lastIndexOf('/') + 1;
  const head = path.slice(0, cut);
  return [/[^/]/.test(head) ? head.replace(/\/+$/, '') : head, path.slice(cut)];
}

function resolveLinks(start, rest, seen) {
  let path = start;
  let left = rest;
  if (left.startsWith('/')) {
    left = left.slice(1);
    path = '/';
  }
  while (left) {
    const cut = left.indexOf('/');
    const name = cut < 0 ? left : left.slice(0, cut);
    left = cut < 0 ? '' : left.slice(cut + 1);
    if (!name || name === '.') continue;
    if (name === '..') {
      if (!path) path = '..';
      else {
        const [head, tail] = splitLast(path);
        path = tail === '..' ? join(join(head, '..'), '..') : head;
      }
      continue;
    }
    const next = join(path, name);
    if (unencodable(next)) throw new Error('a path that the system cannot take');
    let link;
    try {
      link = lstatSync(next).isSymbolicLink();
    } catch {
      link = false;
    }
    if (!link) {
      path = next;
      continue;
    }
    if (seen.has(next)) {
      const known = seen.get(next);
      if (known === null) return [join(next, left), false]; // a loop
      path = known;
      continue;
    }
    seen.set(next, null);
    const [target, resolved] = resolveLinks(path, readlinkSync(next), seen);
    if (!resolved) return [join(target, left), false];
    path = target;
    seen.set(next, path);
  }
  return [path, true];
}

/** `os.path.realpath`. */
export function realPath(path) {
  const [resolved] = resolveLinks('', path, new Map());
  return normalise(resolved.startsWith('/') ? resolved : join(process.cwd(), resolved));
}
