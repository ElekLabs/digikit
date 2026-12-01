// Why a waiter has not got an emulator slot: the admission decision text the waiter wrote (tools/devtools/emu-slot.mjs)
// sorted into classes, in plain words. Pure (no DOM); tests run it under node.

export const REASON_CLASSES = [
  ['budget', 'budget full'],
  ['machine', 'machine busy'],
  ['queue', 'next in line'],
  ['other', 'other'],
];

const num = (m, i = 1) => (m ? Number(m[i]) : undefined);

// { cls, idle?, needed?, budget? } of one decision text. The admit lock and a higher-priority waiter are both a queue:
// the waiter itself is not blocked by the machine, another waiter is deciding ahead of it.
export const classifyReason = (reason) => {
  const text = reason ?? '';
  const budget = /cores (\d+) in use \+ (\d+) > budget (\d+)/.exec(text);
  if (budget) return { cls: 'budget', inUse: Number(budget[1]), needed: Number(budget[2]), budget: Number(budget[3]) };
  const idle = /idle ([\d.]+) < ([\d.]+)/.exec(text);
  if (idle) return { cls: 'machine', idle: num(idle), needed: num(idle, 2) };
  if (/admit lock|higher-priority/.test(text)) return { cls: 'queue' };
  return { cls: 'other' };
};

// The plain-words reason of one waiter. `emu` is { budgeted, actual, budget } of the sample.
export const describeReason = (reason, emu) => {
  const c = classifyReason(reason);
  if (c.cls === 'budget')
    return emu
      ? `budget full (${emu.budgeted} budgeted, ${emu.actual.toFixed(1)} actual)`
      : `budget full (${c.inUse} of ${c.budget} budgeted)`;
  if (c.cls === 'machine') return `machine busy (idle ${c.idle.toFixed(1)}, needs ${c.needed})`;
  if (c.cls === 'queue')
    return /higher-priority/.test(reason ?? '')
      ? 'next in line (behind a higher-priority waiter)'
      : 'next in line (another waiter is deciding)';
  return reason ? reason : 'no decision recorded yet';
};

// Waiters per class: { budget, machine, queue, other }.
export const reasonCounts = (waiting) => {
  const out = { budget: 0, machine: 0, queue: 0, other: 0 };
  for (const w of waiting) out[classifyReason(w.reason).cls] += 1;
  return out;
};

// One sentence for the blocking cause. Queue waiters are secondary: the cause is what the other waiters (the deciding
// one among them) wait on; when every waiter is only queued, the sample's own figures say which limit it is.
export const blockingSummary = (waiting, emu) => {
  if (waiting.length === 0) return undefined;
  const counts = reasonCounts(waiting);
  const parts = [];
  if (counts.budget) parts.push(`${counts.budget} on the core budget`);
  if (counts.machine) parts.push(`${counts.machine} on machine load`);
  if (counts.other) parts.push(`${counts.other} for other reasons`);
  if (parts.length === 0 && emu) {
    const full = emu.budgeted >= emu.budget - 1;
    parts.push(full ? 'queued behind the core budget' : 'queued behind a deciding waiter');
  }
  const queued = counts.queue ? `, ${counts.queue} next in line behind the admit lock` : '';
  return `${parts.join(', ')}${queued}`;
};

// The reason a task waited: the last decision its waiter wrote inside [from, to] of the samples (time order). A queue
// decision is kept only when no other decision was seen; a class that blocks beats one that queues.
export const waitReasonFor = (samples, lane, target, from, to) => {
  let queued;
  let blocking;
  for (const s of samples) {
    if (s.at < from - 4000 || s.at > to + 4000) continue;
    const w = s.waiting.find((x) => x.lane === lane && x.target === target);
    if (!w) continue;
    const item = { reason: w.reason, emu: s.emu, at: s.at };
    if (classifyReason(w.reason).cls === 'queue') queued = item;
    else blocking = item;
  }
  return blocking ?? queued;
};

// The waiters per class over time for the strip under the timeline: [{ at, budget, machine, queue, other }].
export const waitSeries = (samples) => samples.map((s) => ({ at: s.at, ...reasonCounts(s.waiting) }));
