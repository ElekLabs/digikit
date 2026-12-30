// TIA in shadow mode (`mise run tia:explain`): the decision of select.ts over this worktree's map, the real git and the files on disk. It computes;
// nothing is skipped. Owner of the effects (git, hashing, reading the map); the decision is select.ts.
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { type FileChange, hitLines, parseDiff } from './diff-parse.ts';
import { type CoverageMapEntry, mapDir, readMap } from './map-files.ts';
import { decide, type Decision, type SelectedRun } from './select.ts';
import { typeOnlyChange } from './type-strip.ts';
import { wideClassOf } from './wide-class.ts';

const git = (root: string, ...args: string[]) => {
  const done = spawnSync('git', args, { cwd: root, encoding: 'utf8', maxBuffer: 1 << 28 });
  return done.status === 0 ? done.stdout : undefined;
};

/** The git facts the shadow needs (effects, replaceable by fakes). */
export interface GitFacts {
  head: (ref?: string) => string | undefined;
  isAncestor: (a: string, b: string) => boolean;
  time: (commit: string) => number;
  diff: (base: string, head?: string) => string | undefined;
  show: (rev: string | undefined, file: string) => string | undefined;
}

/** The git facts the shadow needs; `root` is the worktree. */
export const gitFacts = (root: string): GitFacts => ({
  head: (ref = 'HEAD') => git(root, 'rev-parse', ref)?.trim(),
  isAncestor: (a: string, b: string) =>
    spawnSync('git', ['merge-base', '--is-ancestor', a, b], { cwd: root }).status === 0,
  time: (c: string) => Number(git(root, 'show', '-s', '--format=%ct', c)) || 0,
  // `head` undefined: the working tree against `base` (tracked changes, staged or not)
  diff: (base: string, head?: string) => git(root, 'diff', '-M', '-U0', '--no-color', base, ...(head ? [head] : [])),
  show: (rev: string | undefined, file: string) =>
    rev
      ? git(root, 'show', `${rev}:${file}`)
      : (() => {
          try {
            return readFileSync(join(root, file), 'utf8');
          } catch {
            return undefined;
          }
        })(),
});

/** The base of the shadow: the newest map commit that is an ancestor of `head` (the last gate this worktree ran), or undefined. */
export const baseOf = (entries: CoverageMapEntry[], head: string, facts: GitFacts): string | undefined =>
  [...new Set(entries.map((e) => e.commit))]
    .filter((c) => facts.isAncestor(c, head))
    .toSorted((a, b) => facts.time(b) - facts.time(a))[0];

/** The changes base..head, with the type-only ones marked. */
/** `head` undefined reads the working tree. */
export const changesOf = (base: string, head: string | undefined, facts: GitFacts): FileChange[] | undefined => {
  const diff = facts.diff(base, head);
  if (diff === undefined) return undefined;
  return parseDiff(diff).map((c) =>
    /\.tsx?$/.test(c.path) &&
    c.status !== 'A' &&
    c.status !== 'D' &&
    typeOnlyChange(facts.show(base, c.oldPath), facts.show(head, c.path))
      ? { ...c, typeOnly: true }
      : c,
  );
};

export interface ShadowOk extends Decision {
  status: 'ok';
  base: string;
  head: string;
  maps: number;
  incomplete: number;
  changed: number;
  typeOnly: string[];
}

/** What the shadow says: `ok` with the decision, or a reason that TIA judges nothing (`status` is the text). */
export type ShadowResult = ShadowOk | { status: string; maps: number };

export const isOk = (r: ShadowResult): r is ShadowOk => r.status === 'ok';

export interface ShadowInput {
  root: string;
  selected: SelectedRun[];
  universe?: string[];
  basic?: string[];
  base?: string;
  worktree?: boolean;
  env?: Record<string, string | undefined>;
  facts?: GitFacts;
}

/**
 * The shadow selection. `selected`: `[{ id, why }]` (the project selection's device runs); `universe`: every device run id; `basic`: the basic
 * check's ids. `base` overrides the base commit. Returns `{ status, ...}`: `status` is `ok`, or a reason TIA says "wide" (nothing to judge by).
 */
export const shadowSelection = ({
  root,
  selected,
  universe = [],
  basic = [],
  base,
  worktree = false,
  env = process.env,
  facts = gitFacts(root),
}: ShadowInput): ShadowResult => {
  const entries = readMap(mapDir(root, env));
  if (entries.length === 0) return { status: 'no map: wide', maps: 0 };
  const head = facts.head();
  if (!head) return { status: 'no head: wide', maps: entries.length };
  const from = base ? facts.head(base) : baseOf(entries, head, facts);
  if (!from) return { status: 'no map: wide (no map commit is an ancestor of the head)', maps: entries.length };
  const changes = changesOf(from, worktree ? undefined : head, facts);
  if (!changes) return { status: `no diff ${from.slice(0, 9)}..${head.slice(0, 9)}: wide`, maps: entries.length };
  const hashes = new Map<string, string | undefined>();
  const hashAt = (file: string) => {
    if (!hashes.has(file)) {
      let sha: string | undefined;
      try {
        sha = createHash('sha256')
          .update(readFileSync(join(root, file)))
          .digest('hex');
      } catch {
        sha = undefined;
      }
      hashes.set(file, sha);
    }
    return hashes.get(file);
  };
  const result = decide({
    selected,
    universe,
    basic,
    entries,
    changes,
    hashAt,
    isAncestor: (c) => facts.isAncestor(c, head),
    wideClass: wideClassOf,
    hitLines,
  });
  return {
    status: 'ok',
    base: from,
    head,
    maps: entries.length,
    incomplete: entries.filter((e) => e.incomplete?.length).length,
    changed: changes.length,
    typeOnly: changes.filter((c) => c.typeOnly).map((c) => c.path),
    ...result,
  };
};
