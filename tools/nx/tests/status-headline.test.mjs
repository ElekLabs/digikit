// The page's verdict, stat tiles and alert cards (tools/nx/status/web/headline.js, alertcards.js) over fake samples.
import { describe, expect, it } from 'vitest';
import { alertCards } from '../status/web/alertcards.js';
import { tiles, verdict } from '../status/web/headline.js';

const sample = (over = {}) => ({
  at: 1_000_000,
  cores: 14,
  busy: 60,
  idle: 5.6,
  load: 8,
  emu: { budgeted: 11, actual: 5.7, budget: 12 },
  slots: [{}, {}, {}, {}, {}],
  waiting: [],
  runs: [{}],
  alerts: [],
  laneCpu: {},
  ...over,
});
const waiters = (n, extra = {}) =>
  Array.from({ length: n }, () => ({
    lane: '/w/a',
    target: 't',
    cores: 1,
    waitedS: 100,
    reason: 'cores 11 in use + 3 > budget 12',
    ...extra,
  }));

describe('verdict', () => {
  it('names the contended case with the budgeted and measured cores', () => {
    const v = verdict(sample({ waiting: waiters(20) }));
    expect(v).toEqual({
      state: 'contended',
      text: 'Contended: 20 tasks waiting for emulator slots; emulators budgeted 11 cores, using 5.7',
    });
  });
  it('tells idle, under-used and healthy apart', () => {
    expect(verdict(sample({ slots: [], runs: [], busy: 3 })).state).toBe('idle');
    const quiet = sample({ emu: { budgeted: 3, actual: 1.4, budget: 12 }, slots: [{}], idle: 9 });
    expect(verdict(quiet).state).toBe('underused');
    expect(verdict(sample()).state).toBe('healthy');
  });
});

describe('tiles', () => {
  const merge = { state: 'held', holder: '/w/gate', pr: 913, since: 100_000, queue: ['x'] };
  it('colours the tiles by state and carries the figures', () => {
    const t = tiles(sample({ waiting: waiters(2, { waitedS: 2460 }), busy: 95 }), { mergeSlot: merge, now: 1_500_000 });
    expect(t.map((x) => [x.id, x.state])).toEqual([
      ['cpu', 'bad'],
      ['emulators', 'warn'],
      ['waiting', 'bad'],
      ['merge', 'warn'],
    ]);
    expect(t[0].value).toBe('13.3 of 14 cores');
    expect(t[2].detail).toContain('longest 41m00s');
    expect(t[3]).toMatchObject({ value: 'gate', detail: 'PR #913, held 23m20s, 1 queued' });
  });
  it('is calm when nothing waits, and idle with no slots or merge file', () => {
    const t = tiles(sample({ slots: [], busy: 10 }), { mergeSlot: { state: 'unknown' }, now: 0 });
    expect(t.map((x) => x.state)).toEqual(['ok', 'idle', 'ok', 'idle']);
  });
});

describe('alert cards', () => {
  it('explains an under-used budget with the number of tasks that could still run', () => {
    const s = sample({
      emu: { budgeted: 9, actual: 3, budget: 12 },
      waiting: waiters(3, { cores: 1 }),
      alerts: [{ id: 'budget-underused', level: 'warn', text: 'x' }],
    });
    const [c] = alertCards(s, {});
    expect(c.body).toBe('Emulators use about 3.0 cores but are budgeted 9 of 12; up to 6 more could run.');
    expect(c.next).toBeTruthy();
  });
  it('flags other lanes using 2 cores or more while a gate runs, never the gate lane', () => {
    const merge = { state: 'held', holder: 'x', lane: '/w/gate', since: 60_000 };
    const s = sample({ waiting: waiters(1), laneCpu: { '/w/gate': 6, '/w/busy': 5, '/w/small': 1, '': 4 } });
    const cards = alertCards(s, { mergeSlot: merge, now: 120_000 });
    expect(cards).toHaveLength(1);
    expect(cards[0].body).toBe(
      'Lane busy uses 5.0 cores while the merge gate in gate runs (held 1m00s) and 1 tasks wait.',
    );
    expect(alertCards(s, { mergeSlot: { ...merge, lane: undefined }, now: 0 })).toEqual([]);
  });
  it('keeps unknown alerts readable', () => {
    expect(alertCards(sample({ alerts: [{ id: 'new', level: 'warn', text: 'hello' }] }), {})[0]).toMatchObject({
      title: 'new',
      body: 'hello',
    });
  });
});
