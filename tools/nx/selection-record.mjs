// The record of one gate selection (`selection.json` in the gate run's trace dir): what the changed files selected, by which rule, and what was
// left out. test-subset.mjs decides (the `why` of each test, `selectedPairs`, `narrowed`, `dropped`); this file only turns that data into the
// record and writes it. The report (gate-history/selection.mjs) reads it with the run's slot and task times; docs/TESTING.md "Selection record".
import { spawnSync } from 'node:child_process';
import { mkdirSync, writeFileSync } from 'node:fs';
import { basename, join } from 'node:path';

export const FILE = 'selection.json';

// The rules a half can be selected by, strongest first: a half chosen by several keeps the first as its `rule`. `named` is a project the
// caller named, `devices` a changed device file, `ports` a firmware declaration or port file, `area` a runtime area, `owner` the project
// owning a changed file, `record` an edit of the test's own file, sources or project.json record, `imports` a changed file in the test's
// import closure, `hub` a hub file, `smoke` the fixed smoke set, `conformance` an owned module's conformance task, `rotation` the rotating
// slice of other-device halves, `affected` and `all`: the full tier (Nx affected, every target).
export const RULES = [
  'named',
  'devices',
  'ports',
  'area',
  'owner',
  'record',
  'imports',
  'hub',
  'smoke',
  'conformance',
  'rotation',
  'affected',
  'all',
];

/** The strongest rule among `reasons` (`[{ rule }]`). */
export const ruleOf = (reasons) =>
  [...reasons].sort((a, b) => RULES.indexOf(a.rule) - RULES.indexOf(b.rule))[0]?.rule ?? 'unknown';

const idOf = ({ project, target }) => `${project}:${target}`;

/**
 * The halves a selection runs, each with its `rule` and every reason, and the halves it skips.
 * `tests`: the selected tests (`why`, `targets`, `rotated`, `narrowed`); `picked`: selectedPairs' result; `pairs`: the pairs that run
 * (`--limit` may cut `picked.pairs`); `smokeHalves`: ids of the smoke set; `mapped`/`deviceFiles`: the changed device files;
 * `skipped`: ids `affected` selects that do not run; `rotation`: `{ n, slice }` or undefined; `primary`: the primary device;
 * `confined`: the change touched only selection files and documentation.
 */
export const halvesOf = ({
  tests,
  picked,
  pairs,
  smokeHalves,
  mapped = [],
  deviceFiles = [],
  skipped,
  rotation,
  primary,
  confined,
}) => {
  const reasons = new Map();
  const add = (id, list) => reasons.set(id, [...(reasons.get(id) ?? []), ...list]);
  for (const t of tests)
    for (const target of t.targets) {
      const rotated = t.rotated?.includes(target);
      add(
        `${t.project}:${target}`,
        rotated ? [{ rule: 'rotation', file: t.file, detail: `slice ${rotation.slice}/${rotation.n}` }] : (t.why ?? []),
      );
    }
  const deviceReasons = mapped
    .filter((m) => deviceFiles.some((d) => m.project === `device ${d}`))
    .map((m) => ({ rule: 'devices', file: m.file, detail: m.project.slice('device '.length) }));
  for (const id of picked.deviceHalves ?? []) add(id, deviceReasons);
  for (const id of picked.conformance ?? []) add(id, [{ rule: 'conformance', detail: id.split(':')[0] }]);
  for (const f of picked.fixed ?? []) add(idOf(f), [{ rule: 'affected', detail: f.project }]);
  if (picked.smoke?.length) for (const id of smokeHalves) add(id, picked.smokeWhy);
  const ran = new Set(pairs.flatMap((p) => (p.project === 'gate-device-smoke' ? smokeHalves : [idOf(p)])));
  const halves = [...reasons].filter(([id]) => ran.has(id)).map(([id, why]) => ({ id, rule: ruleOf(why), why }));
  const narrowed = new Set(tests.flatMap((t) => (t.narrowed ?? []).map((x) => `${t.project}:${x}`)));
  const left = skipped.map((id) => ({
    id,
    why: confined
      ? 'only selection files and documentation changed'
      : narrowed.has(id)
        ? `primary device ${primary}: other-device half of a selected file`
        : 'affected by Nx, no changed file selects it',
  }));
  return { halves, skipped: left };
};

/** The commit and branch facts of a run: lane (worktree name), commit, base, level and flags. */
export const runMeta = (root, { base, level, wide = false, allDevices = false, head = process.env.DIGI_GATE_HEAD }) => {
  const done = spawnSync('git', ['rev-parse', '--short=12', head || 'HEAD'], { cwd: root, encoding: 'utf8' });
  return {
    lane: basename(root),
    commit: done.status === 0 ? done.stdout.trim() : undefined,
    base,
    level,
    wide,
    allDevices,
    at: new Date().toISOString(),
  };
};

/** The record of an ownership selection. `meta`: runMeta; `selection`: baseSelection's selection; the rest as halvesOf. */
export const selectionRecord = ({ meta, selection, ...halfFacts }) => ({
  schema: 1,
  scope: 'owned',
  ...meta,
  changed: selection.changed ?? [],
  dropped: selection.dropped ?? [],
  ...halvesOf({
    tests: selection.tests,
    mapped: selection.mapped,
    deviceFiles: selection.deviceFiles,
    confined: selection.confined,
    ...halfFacts,
  }),
});

/** The record of a run with no ownership selection: `scope` is `affected` (Nx affected) or `all` (every target); no per-half list. */
export const wholeRecord = ({ meta, scope }) => ({
  schema: 1,
  scope,
  ...meta,
  changed: [],
  dropped: [],
  halves: [],
  skipped: [],
});

/** Writes `selection.json` into `dir`; a rerun into the same dir overwrites it. */
export const writeSelection = (dir, record) => {
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, FILE), `${JSON.stringify(record, null, 2)}\n`);
};
