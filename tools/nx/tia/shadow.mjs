// TIA in shadow mode: the decision of select.mjs over this worktree's map, the real git and the files on disk. It computes and records;
// the gate skips nothing. Owner of the effects (git, hashing, reading the map); the decision is select.mjs.
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { hitLines, parseDiff } from './diff-parse.mjs';
import { mapDir, readMap } from './map-files.mjs';
import { decide } from './select.mjs';
import { typeOnlyChange } from './type-strip.mjs';
import { wideClassOf } from './wide-class.mjs';

const git = (root, ...args) => {
  const done = spawnSync('git', args, { cwd: root, encoding: 'utf8', maxBuffer: 1 << 28 });
  return done.status === 0 ? done.stdout : undefined;
};

/** The git facts the shadow needs; `root` is the worktree. */
export const gitFacts = (root) => ({
  head: (ref = 'HEAD') => git(root, 'rev-parse', ref)?.trim(),
  isAncestor: (a, b) => spawnSync('git', ['merge-base', '--is-ancestor', a, b], { cwd: root }).status === 0,
  time: (c) => Number(git(root, 'show', '-s', '--format=%ct', c)) || 0,
  // `head` undefined: the working tree against `base` (tracked changes, staged or not)
  diff: (base, head) => git(root, 'diff', '-M', '-U0', '--no-color', base, ...(head ? [head] : [])),
  show: (rev, file) =>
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
export const baseOf = (entries, head, facts) =>
  [...new Set(entries.map((e) => e.commit))]
    .filter((c) => facts.isAncestor(c, head))
    .toSorted((a, b) => facts.time(b) - facts.time(a))[0];

/** The changes base..head, with the type-only ones marked. */
/** `head` undefined reads the working tree. */
export const changesOf = (base, head, facts) => {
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
}) => {
  const entries = readMap(mapDir(root, env));
  if (entries.length === 0) return { status: 'no map: wide', maps: 0 };
  const head = facts.head();
  const from = base ? facts.head(base) : baseOf(entries, head, facts);
  if (!from) return { status: 'no map: wide (no map commit is an ancestor of the head)', maps: entries.length };
  const changes = changesOf(from, worktree ? undefined : head, facts);
  if (!changes) return { status: `no diff ${from.slice(0, 9)}..${head.slice(0, 9)}: wide`, maps: entries.length };
  const hashes = new Map();
  const hashAt = (file) => {
    if (!hashes.has(file)) {
      let sha;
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

/** The one line the gate prints for a shadow result. */
export const shadowLine = (r, selectedCount) =>
  r.status !== 'ok'
    ? `tia (shadow): ${r.status}: nothing narrowed`
    : `tia (shadow): ${r.base.slice(0, 9)}..${r.head.slice(0, 9)}: of ${selectedCount} device runs it would skip ${r.skip.length} (line level ${r.skip.length + r.lineSkip.length}), add ${r.add.length}; ${r.wide.length ? `wide: ${r.wide.length} select-wide file(s); ` : ''}${r.incomplete} incomplete maps; nothing is skipped`;

/** The record kept in selection.json: counts, the skipped and added runs, the wide files and the reasons of every run. */
export const shadowRecord = (r) =>
  r.status !== 'ok'
    ? { mode: 'shadow', status: r.status, maps: r.maps }
    : {
        mode: 'shadow',
        status: 'ok',
        base: r.base,
        head: r.head,
        maps: r.maps,
        incomplete: r.incomplete,
        changed: r.changed,
        typeOnly: r.typeOnly,
        wide: r.wide,
        skip: r.skip,
        lineSkip: r.lineSkip,
        add: r.add,
        runs: r.runs.map(({ id, keep, reasons }) => ({ id, keep, reasons: reasons.slice(0, 8) })),
      };

/**
 * The shadow of one selection for the gate: prints the tia line and returns the record to keep in selection.json. A failure never throws (the gate goes
 * on) but is printed and recorded as `status: error`. `select` and `log` are the effects.
 */
export const runShadow = ({
  root,
  record,
  basic = [],
  worktree = false,
  universe = [],
  select = shadowSelection,
  log = console.log,
}) => {
  try {
    const shadow = select({ root, selected: record.deviceRuns, basic, worktree, universe });
    log(shadowLine(shadow, record.deviceRuns.length));
    return shadowRecord(shadow);
  } catch (e) {
    log(`tia (shadow) FAILED: ${e.message}: nothing narrowed; the gate goes on`);
    return { mode: 'shadow', status: 'error', error: e.message };
  }
};
