// Alerts as cards: the server's alert (id, level, text) with a plain explanation and a suggested next step, from the
// latest sample. Pure.
import { duration } from './layout.js';

const laneName = (lane) => (lane ? lane.split('/').pop() : '?');
export const GATE_LANE_CORES = 2; // a lane using this many cores while a merge gate runs is worth a card

const budgetGap = (s) => {
  const gap = s.emu.budgeted - s.emu.actual;
  const per = Math.min(...s.waiting.map((w) => w.cores || Infinity));
  const more = Number.isFinite(per) && per > 0 ? Math.floor(gap / per) : 0;
  return { gap, more };
};

const parentText = (d) =>
  `${d.parent ? `parent ${d.parent.name} (pid ${d.parent.pid})` : 'no parent known'}, ${d.tty ? `tty ${d.tty}` : 'no tty'}`;

const explain = {
  'outside-cpu': (a) => ({
    title: 'Load outside every lane',
    body: `${a.text}.`,
    next: a.detail
      ? `Find who started it: pid ${a.detail.pid}, ${parentText(a.detail)}.`
      : 'Find who started it: pid, parent, tty.',
  }),
  'system-indexer': (a) => ({
    title: 'Spotlight is indexing',
    body: `${a.text}.`,
    next: 'Exclude the repository and the lanes directory from Spotlight (System Settings, Spotlight, Search Privacy) so builds stop re-indexing.',
  }),
  'budget-underused': (a, s) => {
    const { more } = budgetGap(s);
    return {
      title: 'Budget full, cores unused',
      body: `Emulators use about ${s.emu.actual.toFixed(1)} cores but are budgeted ${s.emu.budgeted} of ${s.emu.budget}${more > 0 ? `; up to ${more} more could run` : ''}.`,
      next: 'Admission counts the budgeted cores, not the measured ones: check whether the per-mode core estimate is too high for these targets.',
    };
  },
  'waiters-idle': (a, s) => ({
    title: 'Waiting while the machine is idle',
    body: `${s.waiting.length} tasks wait although ${s.idle.toFixed(1)} cores are idle. ${s.waiting[0]?.reason ?? 'No decision recorded yet'}.`,
    next: 'Look at the waiters table for the blocking reason; a stuck admit lock or a stale ticket may hold them.',
  }),
  'slot-overuse': (a) => ({
    title: 'Emulator over its budget',
    body: `${a.text}.`,
    next: 'The slot gives more cores than it was admitted with, so other waiters see a busier machine than the budget says.',
  }),
  'slot-held-during-build': (a) => ({
    title: 'Slot held during a build',
    body: `${a.text}.`,
    next: 'A build inside the slot keeps an emulator slot idle; build before taking the slot.',
  }),
  'tail-alone': (a) => ({
    title: 'Run waiting on one task',
    body: `${a.text}.`,
    next: 'Nothing else of this run can start; check whether this task hangs or just is the longest one.',
  }),
  'duplicate-target': (a) => ({
    title: 'Same target in two lanes',
    body: `${a.text}.`,
    next: 'One of the two runs repeats the work; stop one if the change is the same.',
  }),
  'orphan-emulator': (a) => ({
    title: 'Orphan emulator process',
    body: `${a.text}.`,
    next: 'It has no parent run; stop that pid (and only that one) to free its cores.',
  }),
};

// Cards of the sample's alerts plus the lane cards that need the merge slot: a lane using many cores while a merge
// gate runs and others wait.
export const alertCards = (s, { mergeSlot, now } = {}) => {
  const cards = s.alerts.map((a) => {
    const make = explain[a.id];
    return { id: a.id, level: a.level, ...(make ? make(a, s) : { title: a.id, body: a.text, next: undefined }) };
  });
  // The gate's own lane is `mergeSlot.lane` (resolved by the server); with it unknown nothing is flagged.
  if (mergeSlot?.state === 'held' && mergeSlot.lane) {
    const gate = laneName(mergeSlot.lane);
    for (const [lane, cores] of Object.entries(s.laneCpu))
      if (lane && lane !== mergeSlot.lane && cores >= GATE_LANE_CORES)
        cards.push({
          id: 'lane-during-gate',
          level: 'warn',
          title: `${laneName(lane)} competes with the merge gate`,
          body: `Lane ${laneName(lane)} uses ${cores.toFixed(1)} cores while the merge gate in ${gate} runs${mergeSlot.since && now ? ` (held ${duration((now - mergeSlot.since) / 1000)})` : ''}${s.waiting.length ? ` and ${s.waiting.length} tasks wait` : ''}.`,
          next: 'Pause that lane until the gate finishes, or let it keep going if the gate is not on the clock.',
        });
  }
  return cards;
};
