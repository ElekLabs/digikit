// The headline of the page: one verdict sentence and four stat tiles, derived from the latest sample. Pure.
import { blockingSummary, reasonCounts } from './reasons.js';
import { duration } from './layout.js';

export const FREE_BUDGET_MIN = 4; // cores of unused budget (and idle machine) that make a quiet run "under-used"
export const LONG_WAIT_S = 600;
export const CPU_WARN = 0.7;
export const CPU_BAD = 0.9;
export const MERGE_HELD_WARN_S = 1200;

const plural = (n, one, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;
const laneName = (lane) => (lane ? lane.split('/').pop() : '?');

// { state: 'idle' | 'healthy' | 'contended' | 'underused', text }
export const verdict = (s) => {
  const n = s.waiting.length;
  const running = s.slots.length;
  const { budgeted, actual, budget } = s.emu;
  if (n > 0)
    return {
      state: 'contended',
      text: `Contended: ${plural(n, 'task')} waiting for emulator slots; emulators budgeted ${budgeted} cores, using ${actual.toFixed(1)}`,
    };
  if (running === 0 && s.runs.length === 0 && s.busy < 15)
    return { state: 'idle', text: `Idle: nothing running, machine ${s.busy}% busy` };
  if (s.runs.length > 0 && budget - budgeted >= FREE_BUDGET_MIN && s.idle >= FREE_BUDGET_MIN)
    return {
      state: 'underused',
      text: `Under-used: ${plural(running, 'emulator')} running, ${s.idle.toFixed(1)} cores idle and ${budget - budgeted} of ${budget} budget cores free`,
    };
  return {
    state: 'healthy',
    text: `Healthy: ${plural(running, 'emulator')} running, budgeted ${budgeted} of ${budget} cores, nobody waits`,
  };
};

// Four tiles: { id, label, value, detail, state } with state 'ok' | 'warn' | 'bad' | 'idle'.
export const tiles = (s, { mergeSlot, now }) => {
  const used = (s.cores * s.busy) / 100;
  const share = s.busy / 100;
  const cpu = {
    id: 'cpu',
    label: 'CPU used',
    value: `${used.toFixed(1)} of ${s.cores} cores`,
    detail: `${s.busy}% busy, load ${s.load.toFixed(1)}, ${s.idle.toFixed(1)} idle`,
    state: share >= CPU_BAD ? 'bad' : share >= CPU_WARN ? 'warn' : 'ok',
  };
  const gap = s.emu.budgeted - s.emu.actual;
  const emu = {
    id: 'emulators',
    label: 'Emulators',
    value: `${s.slots.length} running`,
    detail: `budgeted ${s.emu.budgeted}, actual ${s.emu.actual.toFixed(1)} cores (budget ${s.emu.budget})`,
    state:
      s.slots.length === 0
        ? 'idle'
        : s.waiting.length > 0 && gap >= FREE_BUDGET_MIN / 2 && s.emu.actual < 0.6 * s.emu.budgeted
          ? 'warn'
          : 'ok',
  };
  const longest = Math.max(0, ...s.waiting.map((w) => w.waitedS));
  const cause = blockingSummary(s.waiting, s.emu);
  const waiting = {
    id: 'waiting',
    label: 'Waiting',
    value: String(s.waiting.length),
    detail: s.waiting.length ? `longest ${duration(longest)}; ${cause}` : 'nobody waits for a slot',
    state: s.waiting.length === 0 ? 'ok' : longest >= LONG_WAIT_S ? 'bad' : 'warn',
  };
  const m = mergeSlot ?? { state: 'unknown' };
  const heldS = m.since ? Math.max(0, (now - m.since) / 1000) : undefined;
  const merge =
    m.state === 'held'
      ? {
          id: 'merge',
          label: 'Merge slot',
          value: laneName(m.holder),
          detail: `${m.pr ? `PR #${m.pr}` : 'no PR'}${heldS === undefined ? '' : `, held ${duration(heldS)}`}${m.queue.length ? `, ${m.queue.length} queued` : ''}`,
          state: heldS !== undefined && heldS >= MERGE_HELD_WARN_S ? 'warn' : 'ok',
        }
      : {
          id: 'merge',
          label: 'Merge slot',
          value: m.state === 'free' ? 'free' : 'unknown',
          detail:
            m.state === 'free' ? (m.queue.length ? `${m.queue.length} queued` : 'nobody queued') : 'no merge-slot.json',
          state: 'idle',
        };
  return [cpu, emu, waiting, merge];
};

export { reasonCounts };
