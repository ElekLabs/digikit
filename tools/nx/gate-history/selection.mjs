// The selection report (`gate-history.mjs --selection`): minutes of device runs by the rule that selected them, with the headline numbers
// of docs/plans/test-selection-by-reads.md section 3. The selection comes from selection.json of each gate run dir
// (tools/nx/selection-record.mjs); the times from the run's nx-profile.json and slots-trace.json (trace-rows.mjs). A run dir without
// selection.json is "unrecorded". Reports, never gate failures.
import { existsSync, readFileSync, readdirSync, realpathSync } from 'node:fs';
import { join } from 'node:path';
import { DEVICES } from '../device-owners.mjs';
import { FILE } from '../selection-record.mjs';
import { CACHE_HITS, EXECUTED, readRunsFrom } from './database.mjs';
import { readLanes } from './lanes.mjs';
import { readProfile, readSlots, taskRows } from './trace-rows.mjs';

const LEAF = new RegExp(`^test-device(?:-full)?--(?:.+--)?(?:${DEVICES.join('|')})$`);
const isDeviceRun = (target) => LEAF.test(target);
const deviceRunKey = (key) => isDeviceRun(key.slice(key.indexOf(':') + 1));
const minutes = (ms) => ms / 60000;

/** The stamp of a gate run dir (`2026-12-04T17-09-12-683Z[-device]`) as epoch ms; NaN for another name. */
export const stampMs = (name) => Date.parse(name.replace(/^(.*T\d\d)-(\d\d)-(\d\d)-(\d+Z).*$/, '$1:$2:$3.$4'));

/**
 * Device run minutes by selection rule. `entries`: `[{ record, rows }]`, one per gate run dir: `record` is its selection.json (or null) and `rows` its
 * taskRows. A run without a record is `unrecorded`; a run of scope `affected` or `all` has no per-device run list, so its device runs count under that scope; in an
 * owned run a device run missing from the record counts as `unlisted`. Returns `[{ rule, deviceRuns, taskMin, waitMin, runMin }]`, most task-minutes first.
 */
export const minutesByRule = (entries) => {
  const by = new Map();
  for (const { record, rows } of entries) {
    const ruleOfDeviceRun = new Map((record?.deviceRuns ?? []).map((h) => [h.id, h.rule]));
    for (const row of rows.filter((r) => deviceRunKey(r.key))) {
      const rule = !record
        ? 'unrecorded'
        : record.scope === 'owned'
          ? (ruleOfDeviceRun.get(row.key) ?? 'unlisted')
          : record.scope;
      const at = by.get(rule) ?? { rule, deviceRuns: 0, taskMin: 0, waitMin: 0, runMin: 0 };
      at.deviceRuns += 1;
      at.taskMin += row.total / 60;
      at.waitMin += row.wait / 60;
      at.runMin += row.run / 60;
      by.set(rule, at);
    }
  }
  return [...by.values()].toSorted((a, b) => b.taskMin - a.taskMin);
};

/**
 * The section 3 headline numbers from Nx task runs. `executed` and `replays`: runs with Nx statuses success/failure and cache hits (database.mjs).
 * Returns the device task-minutes and their share of all executed task-minutes, the device run cache-hit rate and the failed device runs by
 * count: `{ deviceMin, allMin, share, hits, executedDeviceRuns, hitRate, failers: [{ id, n }] }`.
 */
export const headline = (executed, replays, top = 10) => {
  const deviceRun = (run) => isDeviceRun(run.target);
  const device = executed.filter(deviceRun);
  const hits = replays.filter(deviceRun).length;
  const failed = new Map();
  for (const run of device.filter((r) => r.code !== 0)) failed.set(run.id, (failed.get(run.id) ?? 0) + 1);
  const allMin = minutes(executed.reduce((t, r) => t + r.ms, 0));
  const deviceMin = minutes(device.reduce((t, r) => t + r.ms, 0));
  return {
    deviceMin,
    allMin,
    share: allMin ? deviceMin / allMin : 0,
    hits,
    executedDeviceRuns: device.length,
    hitRate: hits + device.length ? hits / (hits + device.length) : 0,
    failers: [...failed]
      .map(([id, n]) => ({ id, n }))
      .toSorted((a, b) => b.n - a.n || a.id.localeCompare(b.id))
      .slice(0, top),
  };
};

/** The most recent failure text of each Nx task among the records: the `error` of a failed test or of a failing hook (`suite-error`). */
export const lastErrors = (records) => {
  const last = new Map();
  const at = (r) => r.end ?? r.at;
  for (const r of records.filter((x) => x.error && x.task && (x.state === 'failed' || x.type === 'suite-error')))
    if (!last.has(r.task) || at(r) > at(last.get(r.task))) last.set(r.task, r);
  return new Map([...last].map(([task, r]) => [task, r.error]));
};

/** The gate run dirs of every worktree's out/runs/gate newer than `since` (a shared out/ is read once), as `[{ dir, at }]`. */
export const gateRunDirs = (worktrees, since, fs = { readdirSync, realpathSync }) => {
  const seen = new Set();
  const out = [];
  for (const wt of worktrees) {
    let gate;
    try {
      gate = fs.realpathSync(join(wt, 'out/runs/gate'));
    } catch {
      continue;
    }
    if (seen.has(gate)) continue;
    seen.add(gate);
    for (const name of fs.readdirSync(gate)) {
      const at = stampMs(name);
      if (at >= since) out.push({ dir: join(gate, name), at });
    }
  }
  return out.toSorted((a, b) => a.at - b.at);
};

/** The selection record and task rows of a gate run dir; `record` is null for an older run, `rows` empty without an Nx profile. */
export const readEntry = (dir) => {
  const file = join(dir, FILE);
  let record = null;
  if (existsSync(file))
    try {
      record = JSON.parse(readFileSync(file, 'utf8'));
    } catch {
      record = null; // a torn write
    }
  return { dir, record, rows: taskRows(readProfile(dir), readSlots(dir)) };
};

const fixed = (n, width) => n.toFixed(1).padStart(width);

/** The report text. `rules`: minutesByRule; `head`: headline; `errors`: lastErrors; `recorded`/`dirs`: run dirs with a record, and all. */
export const renderSelection = ({ since, rules, head, errors, dirs, recorded, lanes }) => {
  const lines = [
    `selection report since ${new Date(since).toISOString().slice(0, 10)}`,
    `headline (Nx task history, ${lanes} worktrees)`,
    `  device task-minutes ${head.deviceMin.toFixed(0)} of ${head.allMin.toFixed(0)} (${(head.share * 100).toFixed(0)}%)`,
    `  device run cache-hit rate ${(head.hitRate * 100).toFixed(1)}% (${head.hits} replays, ${head.executedDeviceRuns} executions)`,
    `  top repeat failers (failed device run executions)`,
  ];
  for (const f of head.failers) {
    const text = errors.get(f.id);
    lines.push(`    ${String(f.n).padStart(4)}  ${f.id}${text ? `  last: ${text.split('\n')[0].slice(0, 100)}` : ''}`);
  }
  lines.push(
    `minutes of device runs by selection rule (${dirs} gate run dirs, ${recorded} with selection.json)`,
    '  rule          device runs  task-min  slot-wait  run-min',
  );
  for (const r of rules)
    lines.push(
      `  ${r.rule.padEnd(12)}  ${String(r.deviceRuns).padStart(6)}  ${fixed(r.taskMin, 8)}  ${fixed(r.waitMin, 9)}  ${fixed(r.runMin, 7)}`,
    );
  return lines.join('\n');
};

/** The whole report for `worktrees` since `since` (epoch ms): `testRecords` are the per-test records (tests.mjs readTestFiles). */
export const selectionReport = (worktrees, since, { top = 10, testRecords = [] } = {}) => {
  const read = (dir, sinceMs, statuses) => readRunsFrom(dir, sinceMs, statuses);
  const lanes = readLanes(worktrees, since, (dir, s) => read(dir, s, [...EXECUTED, ...CACHE_HITS]));
  const all = lanes.flatMap((l) => l.runs);
  const head = headline(
    all.filter((r) => EXECUTED.includes(r.status)),
    all.filter((r) => CACHE_HITS.includes(r.status)),
    top,
  );
  const entries = gateRunDirs(worktrees, since).map(({ dir }) => readEntry(dir));
  return renderSelection({
    since,
    rules: minutesByRule(entries),
    head,
    errors: lastErrors(testRecords),
    dirs: entries.length,
    recorded: entries.filter((e) => e.record).length,
    lanes: lanes.length,
  });
};
