// The one owner of "a baseline only shrinks". A baseline is a committed list of offenders that are tolerated until fixed. Comparing it with its own
// file would let `--write` or a hand edit add an offender, so the list is compared with the version at the merge-base with origin/main: an entry that
// is not there is new and fails. A baseline that did not exist at the merge-base is the one that introduces the ratchet and stands as written.
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const git = (root, ...args) =>
  execFileSync('git', args, {
    cwd: root,
    encoding: 'utf8',
    maxBuffer: 64 * 1024 * 1024,
    stdio: ['ignore', 'pipe', 'pipe'],
  });

/** The text of `rel` at the merge-base of HEAD and origin/main; undefined when the file did not exist there. */
export const textAtMergeBase = (root, rel, upstream = 'origin/main') => {
  const base = git(root, 'merge-base', 'HEAD', upstream).trim();
  try {
    return git(root, 'show', `${base}:${rel}`);
  } catch {
    return undefined;
  }
};

/** Renamed files since the merge-base, new path -> old path: a moved offender is the same offender, not a new one. */
export const renamedSince = (root, upstream = 'origin/main') => {
  const base = git(root, 'merge-base', 'HEAD', upstream).trim();
  const out = new Map();
  for (const line of git(root, 'diff', '-M', '--name-status', base).split('\n')) {
    const [status, from, to] = line.split('\t');
    if (status?.startsWith('R') && to) out.set(to, from);
  }
  return out;
};

/** An entry with its path part (the whole entry, or what precedes `: ` in `path: rule #n`) mapped through the rename map. */
const unrenamed = (x, renamed) => {
  if (renamed.has(x)) return renamed.get(x);
  const cut = x.indexOf(': ');
  return cut > 0 && renamed.has(x.slice(0, cut)) ? `${renamed.get(x.slice(0, cut))}${x.slice(cut)}` : x;
};

/** The entries of `now` that are not in `was`, a renamed one counting as its old path (`was` undefined: nothing is new). */
export const added = (now, was, renamed = new Map()) =>
  was === undefined ? [] : now.filter((x) => !was.includes(x) && !was.includes(unrenamed(x, renamed)));

/**
 * The list of a baseline file at the merge-base: `pick` takes the parsed JSON to the entries. Undefined when the file is new.
 */
export const listAtMergeBase = (root, rel, pick) => {
  const text = textAtMergeBase(root, rel);
  return text === undefined ? undefined : pick(JSON.parse(text));
};

/** The entries of the committed baseline `rel` (read from disk) that the merge-base version does not have: the growth a ratchet refuses. */
export const growth = (root, rel, pick) =>
  added(pick(JSON.parse(readFileSync(join(root, rel), 'utf8'))), listAtMergeBase(root, rel, pick), renamedSince(root));

/** What `--write` may write: the offenders `found` that the merge-base baseline already lists (a new offender is refused, not written). */
export const shrunk = (root, rel, pick, found) => {
  const was = listAtMergeBase(root, rel, pick);
  const refused = added(found, was, renamedSince(root));
  return { keep: found.filter((x) => !refused.includes(x)), refused };
};
