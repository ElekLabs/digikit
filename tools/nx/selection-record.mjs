// The record of one gate selection (`selection.json` in the gate run's trace dir): what the changed files selected, by which rule, and what was
// left out. test-subset.mjs decides (the `why` of each test, `selectedPairs`, `narrowed`, `dropped`); this file only turns that data into the
// record and writes it. The report (gate-history/selection.mjs) reads it with the run's slot and task times; docs/TESTING.md "Selection record".
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { basename, join, resolve } from 'node:path';

export const FILE = 'selection.json';

// The rules a device run can be selected by, strongest first: a device run chosen by several keeps the first as its `rule`. `named` is a project the
// caller named, `devices` a changed device file, `ports` a firmware declaration or port file, `area` a runtime area, `owner` the project
// owning a changed file, `record` an edit of the test's own file, sources or project.json record, `imports` a changed file in the test's
// import closure, `basic-check` the basic device check, `conformance` an owned module's conformance task, `affected` and `all`: the full tier (Nx affected, every target).
export const RULES = [
  'named',
  'devices',
  'ports',
  'area',
  'owner',
  'record',
  'imports',
  'basic-check',
  'conformance',
  'affected',
  'all',
];

/** The strongest rule among `reasons` (`[{ rule }]`). */
export const ruleOf = (reasons) =>
  [...reasons].toSorted((a, b) => RULES.indexOf(a.rule) - RULES.indexOf(b.rule))[0]?.rule ?? 'unknown';

const idOf = ({ project, target }) => `${project}:${target}`;

/**
 * The device runs a selection runs, each with its `rule` and every reason, and the device runs it skips.
 * `tests`: the selected tests (`why`, `targets`); `picked`: selectedPairs' result; `ran`: ids of the device runs that run (ranDeviceRuns;
 * `--limit` may cut `picked.pairs`); `basicDeviceRuns`: ids of the basic device check; `mapped`/`deviceFiles`: the changed device files;
 * `skipped`: `{ id, why }` of what `affected` selects and does not run (skippedDeviceRuns).
 */
export const deviceRunsOf = ({ tests, picked, ran, basicDeviceRuns, mapped = [], deviceFiles = [], skipped }) => {
  const reasons = new Map();
  const add = (id, list) => reasons.set(id, [...(reasons.get(id) ?? []), ...list]);
  for (const t of tests) for (const target of t.targets) add(`${t.project}:${target}`, t.why ?? []);
  const deviceReasons = mapped
    .filter((m) => deviceFiles.some((d) => m.project === `device ${d}`))
    .map((m) => ({ rule: 'devices', file: m.file, detail: m.project.slice('device '.length) }));
  for (const id of picked.deviceRuns ?? []) add(id, deviceReasons);
  for (const id of picked.conformance ?? []) add(id, [{ rule: 'conformance', detail: id.split(':')[0] }]);
  for (const f of picked.fixed ?? []) add(idOf(f), [{ rule: 'affected', detail: f.project }]);
  if (picked.basicCheck?.length) for (const id of basicDeviceRuns) add(id, picked.basicWhy);
  const deviceRuns = [...reasons].filter(([id]) => ran.has(id)).map(([id, why]) => ({ id, rule: ruleOf(why), why }));
  return { deviceRuns, skipped };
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
    ...(process.env.DIGI_DEVICE_RUN_OK && { deviceRunOk: process.env.DIGI_DEVICE_RUN_OK }),
  };
};

/** The record of an ownership selection. `meta`: runMeta; `selection`: baseSelection's selection; the rest as deviceRunsOf. */
export const selectionRecord = ({ meta, selection, ...deviceRunFacts }) => ({
  schema: 1,
  scope: 'owned',
  ...meta,
  changed: selection.changed ?? [],
  dropped: selection.dropped ?? [],
  ...deviceRunsOf({
    tests: selection.tests,
    mapped: selection.mapped,
    deviceFiles: selection.deviceFiles,
    ...deviceRunFacts,
  }),
});

/** The record of a run with no ownership selection: `scope` is `affected` (Nx affected) or `all` (every target); no per-device run list. */
export const wholeRecord = ({ meta, scope }) => ({
  schema: 1,
  scope,
  ...meta,
  changed: [],
  dropped: [],
  deviceRuns: [],
  skipped: [],
});

/**
 * Where a run writes its record: the gate's trace dir (`DIGI_TRACE_DIR`, which gate.mjs sets) when there is one, otherwise a directory of its own under `out/runs/gate`
 * for a direct `test-subset --gate --run` (the same place and stamp format as the gate's), and none for a run that is not a gate run.
 */
export const recordDir = ({ env, gate, root, now = new Date() }) =>
  env.DIGI_TRACE_DIR ||
  (gate ? resolve(root, 'out/runs/gate', `${now.toISOString().replace(/[:.]/g, '-')}-subset`) : undefined);

/** Writes `selection.json` into `dir`; a rerun into the same dir overwrites it. */
export const writeSelection = (dir, record) => {
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, FILE), `${JSON.stringify(record, null, 2)}\n`);
};

// How a gate run ended, beside its selection record: `outcome.json` holds the exit status and the commit. A gate that is killed writes nothing,
// which reads as not passed. The re-proof (`gate --explain --reprove-from`) trusts only a commit with a passed `all` or `merge` run.
export const OUTCOME = 'outcome.json';

/** Writes `outcome.json` into `dir`: the exit `status` of the gate run at `meta.commit` (runMeta's). */
export const writeOutcome = (dir, { meta, status }) => {
  mkdirSync(dir, { recursive: true });
  writeFileSync(
    join(dir, OUTCOME),
    `${JSON.stringify({ schema: 1, commit: meta.commit, status, at: new Date().toISOString() }, null, 2)}\n`,
  );
};

/** The levels whose passed run proves the device tests of a commit. */
export const DEVICE_GATE_LEVELS = ['all', 'merge'];

/**
 * The gate runs under `gateDir` (any lane: `out/` is shared) that passed on a device-gate level, newest first: `[{ commit, dir }]` with the
 * 12-character commit. A run counts when its `selection.json` has a device-gate `level` and its `outcome.json` has status 0 at the same commit.
 */
export const passedGates = (gateDir, fs = { exists: existsSync, list: readdirSync, read: readFileSync }) => {
  if (!fs.exists(gateDir)) return [];
  const readJson = (file) => {
    try {
      return JSON.parse(fs.read(file, 'utf8'));
    } catch {
      return undefined;
    }
  };
  const passed = [];
  for (const name of fs.list(gateDir).toSorted().toReversed()) {
    const dir = join(gateDir, name);
    const outcome = readJson(join(dir, OUTCOME));
    if (outcome?.status !== 0 || !outcome.commit) continue;
    const record = readJson(join(dir, FILE));
    if (DEVICE_GATE_LEVELS.includes(record?.level) && record.commit === outcome.commit)
      passed.push({ commit: outcome.commit, dir });
  }
  return passed;
};
