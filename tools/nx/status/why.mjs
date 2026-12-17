// WHY IDLE: one line from a snapshot. Pure.
const names = (list) => list.map((e) => e.target ?? `pid ${e.pid}`).join(', ');
const BUDGET = /> budget \d+/;

export const whyIdle = ({ emulators, waiting, runs, other, machine }) => {
  const load = [...other.build, ...other.busy].toSorted((a, b) => b.cpu - a.cpu)[0];
  const loadText = load ? `${load.command} ${load.cpu.toFixed(0)}%${load.lane ? ` in ${load.lane}` : ''}` : undefined;
  if (waiting.length === 0 && emulators.length > 0) return `tail: ${names(emulators)}`;
  const byBudget = waiting.filter((w) => BUDGET.test(w.reason ?? ''));
  if (byBudget.length > 0) {
    const used = machine?.emulatorCores.used;
    const cap = machine?.emulatorCores.budget;
    const actual = emulators.reduce((sum, e) => sum + e.cpu / 100, 0);
    const figures = machine ? `: ${used} of ${cap} cores budgeted, ${actual.toFixed(1)} in use by the emulators` : '';
    return `budget full, ${byBudget.length} waiting on the core budget${figures}`;
  }
  const byIdle = waiting.filter((w) => w.idle !== undefined);
  if (byIdle.length > 0) {
    const head = byIdle[0];
    const biggest = loadText ? `; biggest other load: ${loadText}` : '; no other load above 50%';
    return `${waiting.length} waiting on the idle check: idle ${head.idle.toFixed(1)} < ${head.needed}${biggest}`;
  }
  if (waiting.length > 0) return `${waiting.length} waiting: ${waiting[0].reason ?? 'no decision recorded yet'}`;
  const busy = machine?.busy.overall ?? 0;
  if (runs.length > 0)
    return `no emulators and no waiters: the runs are on tasks that need no slot${busy > 0 ? ` (machine ${busy}% busy)` : ''}${loadText ? `; biggest other load: ${loadText}` : ''}`;
  if (loadText || busy >= 20)
    return `no runs of ours; the machine is ${busy}% busy${loadText ? `; biggest other load: ${loadText}` : ''}`;
  return 'nothing running';
};
