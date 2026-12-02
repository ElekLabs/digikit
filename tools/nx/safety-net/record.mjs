// The safety-net record: the device tests run with the full daemon key (`DIGI_DAEMON_KEY=full`), which catches a file wrongly
// classified as plumbing in tools/devtools/emud_key.py. Pure logic: what a run leaves behind, and when the last run is too old.
// The file is `<git common dir>/safety-net.json`, shared by every worktree (docs/TESTING.md "Safety net"). tools/nx/safety-net.mjs writes it.
import { FAILED_TASK_TICK } from '../gate-overlap.mjs';

export const MAX_HOURS = 24;
export const MAX_MERGES = 5;
export const KEEP_RUNS = 30;

// The half ids (`project:target`) named by the failed-task lines of a run's output.
export const failedHalves = (lines) => [
  ...new Set(
    lines
      .filter((line) => FAILED_TASK_TICK.test(line))
      .flatMap((line) => {
        // the compactor's `✖ project:target  at N s` or Nx's raw `✖ nx run project:target`
        const found = /(?:nx run |✖ )(\S+:\S+)/.exec(line);
        return found ? [found[1].split(':').slice(0, 2).join(':')] : [];
      }),
  ),
];

// How many halves a run's output says it ran: the rig preflight line of test-subset, else the finished-task lines.
export const halvesRun = (lines) => {
  const preflight = lines.map((l) => /rig preflight: (\d+) halves/.exec(l)).find(Boolean);
  const ticks = lines.filter((l) => /^(?:\[\w+\]\s+)?[✔✖]/.test(l)).length;
  return Math.max(preflight ? Number(preflight[1]) : 0, ticks);
};

// A run: `failed` is [{ id, guestKey }], `guestKey` 'pass' | 'fail' | 'unchecked' (the same half re-run with the guest key).
// `result`: 'pass', 'fail', or 'none' when the selection was empty. `limit` marks a bounded (partial) run.
export const makeRun = ({ at, commit, base, tier, halves, failed, minutes, limit, onMain }) => ({
  at,
  commit,
  base,
  tier,
  key: 'full',
  result: halves === 0 ? 'none' : failed.length ? 'fail' : 'pass',
  halves,
  failed,
  minutes,
  ...(limit ? { limit } : {}),
  onMain: Boolean(onMain),
});

// The failing halves that pass with the guest key: a file the guest key does not see changed the outcome, so it is probably
// misclassified as plumbing.
export const misclassified = (run) => (run?.failed ?? []).filter((f) => f.guestKey === 'pass').map((f) => f.id);

export const parseRecord = (text) => {
  try {
    const record = JSON.parse(text);
    return { version: 1, runs: Array.isArray(record.runs) ? record.runs : [] };
  } catch {
    return { version: 1, runs: [] };
  }
};

export const addRun = (record, run) => ({ version: 1, runs: [...record.runs, run].slice(-KEEP_RUNS) });

// The runs that count for staleness: a bounded run (`limit`) proves only its slice, so it does not freshen the record.
export const lastFullRun = (record) => [...record.runs].reverse().find((run) => !run.limit);

const ago = (ms) => {
  const hours = ms / 3600000;
  return hours >= 48
    ? `${Math.round(hours / 24)} d`
    : hours >= 1
      ? `${Math.round(hours)} h`
      : `${Math.max(1, Math.round(ms / 60000))} min`;
};

// One line for status and the history: the last run, its commit, the outcome and the misclassification signal.
export const describeRun = (run, now) => {
  if (!run) return 'safety net: never run (mise run test:safety-net)';
  const bad = misclassified(run);
  const outcome =
    run.result === 'none'
      ? 'nothing selected'
      : run.result === 'pass'
        ? `pass, ${run.halves} halves`
        : `FAIL ${run.failed.length} of ${run.halves} halves` +
          (bad.length ? `, ${bad.length} pass with the guest key (misclassified plumbing?)` : '');
  return `safety net: ${ago(now - run.at)} ago, ${run.commit.slice(0, 9)}, ${run.tier} tier${run.limit ? ` (limit ${run.limit})` : ''}, ${outcome}`;
};

// The one-line warning, or undefined. `mergesBehind`: merges on origin/main after the run's commit (undefined: not known).
export const staleness = ({ record, now, mergesBehind, maxHours = MAX_HOURS, maxMerges = MAX_MERGES }) => {
  const run = lastFullRun(record);
  if (!run) return 'WARNING: the safety net (full daemon key) has never run: mise run test:safety-net';
  const age = now - run.at;
  const reasons = [];
  if (age > maxHours * 3600000) reasons.push(`${ago(age)} old (limit ${maxHours} h)`);
  if (mergesBehind === undefined) reasons.push('its commit is not in this clone');
  else if (mergesBehind > maxMerges) reasons.push(`${mergesBehind} merges behind origin/main (limit ${maxMerges})`);
  return reasons.length
    ? `WARNING: the safety net (full daemon key) last ran ${reasons.join(', ')}: mise run test:safety-net`
    : undefined;
};

// Failures with a misclassification signal are as loud as staleness.
export const failureWarning = (record) => {
  const run = lastFullRun(record) ?? record.runs.at(-1);
  if (!run || run.result !== 'fail') return undefined;
  const bad = misclassified(run);
  return `WARNING: the last safety-net run failed ${run.failed.length} halves${bad.length ? `; ${bad.join(' ')} pass with the guest key: a plumbing entry in emud_key.py may be wrong` : ''}`;
};
