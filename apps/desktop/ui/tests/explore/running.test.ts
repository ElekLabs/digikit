import type { LiveFunction, LiveWindow } from '@digi/workbench-core/live/live-window.ts';
import type { LiveRunState } from '@digi/workbench-core/live/live-run.ts';
import { functionKey } from '@digi/workbench-core/function-id.ts';
import { expect, it } from 'vitest';
import { liveHighlight, recentFunctions, smoothedShares } from '../../src/explore/live/live-highlight';
import { keepOrder, runningRows, type RunningFilters } from '../../src/explore/live/running-rows';
import { runningStatus } from '../../src/explore/live/running-status';

const ran = (entry: number, share?: number, name: string | null = null): LiveFunction => ({
  id: { release: 'demo', cpu: 'coldfire', entry },
  ref: { cpu: 'coldfire', entry, name, label: null, nameSource: null, mark: null, carriedFrom: null },
  share,
});

const made = (functions: LiveFunction[], more: Partial<LiveWindow> = {}): LiveWindow => ({
  number: 1,
  durationMs: 1000,
  processor: 'main',
  release: 'demo',
  measures: { cpus: ['coldfire'], share: false, ran: true, calls: true },
  functions,
  modules: [],
  unidentified: { addresses: 0 },
  ...more,
});

const key = (entry: number) => functionKey({ release: 'demo', cpu: 'coldfire', entry });

it('lights what ran evenly, and what ran before dimmer until it is gone', () => {
  const lights = liveHighlight(
    [made([ran(1)]), made([ran(2)]), made([ran(3)]), made([ran(4)]), made([ran(5), ran(3)])],
    ['coldfire'],
  ).lights;

  expect([...lights].map(([at, light]) => [at, light.strength, light.order])).toEqual([
    [key(5), 1, undefined],
    [key(3), 1, undefined],
    [key(4), 0.6, undefined],
    [key(2), 0.2, undefined],
  ]);
  expect(lights.get(key(4))!.note).toBe('ran 1 window ago');
});

it('makes the more of the time the brighter, where the cost is measured', () => {
  const found = liveHighlight([made([ran(1, 0.4), ran(2, 0.001), ran(3)])], ['coldfire']);
  const strength = (entry: number) => found.lights.get(key(entry))!.strength!;

  expect(strength(1)).toBe(1);
  expect(strength(2)).toBeGreaterThan(0.4);
  expect(strength(2)).toBeLessThan(0.5);
  // nothing was sampled in it: it ran, and that is all that is known
  expect(strength(3)).toBe(1);
  expect(found.lights.get(key(1))!.note).toBe('ran, 40.0 % of the instructions');
});

it.each<[string, RunningFilters, number[]]>([
  ['everything, named first and by name', { text: '', namedOnly: false }, [3, 1, 2]],
  ['named only', { text: '', namedOnly: true }, [3, 1]],
  ['a text', { text: 'rate', namedOnly: false }, [3]],
  ['an address', { text: '0x2', namedOnly: false }, [2]],
  ['the other processor', { text: '', namedOnly: false, cpu: 'sharc' }, []],
])('lists of the running functions %s', (_name, filters, entries) => {
  const recent = recentFunctions([made([ran(1, 0.1, 'Volume'), ran(2, 0.9), ran(3, 0.2, 'Rate')])]);
  expect(runningRows(recent, filters).map((row) => row.kind === 'function' && row.entry)).toEqual(entries);
});

it('says in a sentence that some code has no name, and how much for who asks', () => {
  const said = runningStatus(measuring(made([ran(1)], { unidentified: { addresses: 1503 } })), 'demo')!;
  expect(said.more).toEqual({
    text: 'Some code has no name yet.',
    detail: '1,503 instructions ran that no function of the database and no symbol of ours holds.',
  });
  expect(runningStatus(measuring(made([ran(1)])), 'demo')!.more).toBeUndefined();
});

const costed = (...functions: LiveFunction[]) =>
  made(functions, { measures: { cpus: ['coldfire'], share: 'sampled', ran: true, calls: true } });

it.each<[string, LiveWindow[], [number, number][]]>([
  ['nothing where no cost is measured', [made([ran(1, 0.5)])], []],
  [
    'the mean of the windows, none counted where not seen',
    [costed(ran(1, 0.4)), costed(ran(2, 0.2))],
    [
      [1, 0.2],
      [2, 0.1],
    ],
  ],
  ['not of a window without cost', [made([ran(1)]), costed(ran(1, 0.4))], [[1, 0.4]]],
  [
    'only of the last windows',
    [costed(ran(9, 1)), costed(ran(1, 0.4)), costed(ran(1, 0.4)), costed(ran(1, 0.4)), costed(ran(1, 0.4))],
    [[1, 0.4]],
  ],
])('smooths the shares: %s', (_name, windows, shares) => {
  expect([...smoothedShares(windows)]).toEqual(shares.map(([entry, share]) => [key(entry), expect.closeTo(share)]));
});

const all = { text: '', namedOnly: false };
const row = (entry: number) => runningRows(recentFunctions([made([ran(entry)])]), all)[0]!;
const entries = (rows: readonly { entry: number }[]) => rows.map((found) => found.entry);

it.each<[string, [number, number][], number[]]>([
  ['by name without a cost', [], [3, 1, 2]],
  [
    'the most of the time first',
    [
      [2, 0.5],
      [1, 0.3],
      [3, 0.1],
    ],
    [2, 1, 3],
  ],
  ['equal shares and the unsampled by name', [[2, 0.5]], [2, 3, 1]],
])('orders the list %s', (_name, shares, order) => {
  const recent = recentFunctions([made([ran(1, 0, 'Volume'), ran(2), ran(3, 0, 'Rate')])]);
  const byKey = new Map(shares.map(([entry, share]) => [key(entry), share]));
  expect(entries(runningRows(recent, all, byKey))).toEqual(order);
});

it.each<[string, number[], number[], number[]]>([
  ['rows stay where they are', [1, 2, 3], [3, 1, 2], [1, 2, 3]],
  ['a new one comes last', [1, 2], [3, 2, 1], [1, 2, 3]],
  ['one that no longer runs keeps its place', [1, 2, 3], [3, 1], [1, 2, 3]],
])('while somebody is in the list, %s', (_name, shown, next, order) => {
  expect(entries(keepOrder(shown.map(row), next.map(row)))).toEqual(order);
});

const measuring = (window?: LiveWindow): LiveRunState => ({
  name: 'measuring',
  processor: 'main',
  release: window ? window.release : 'demo',
  measures: { cpus: ['coldfire'], share: false, ran: true, calls: true },
  notes: [],
  window,
});

it.each<[string, LiveRunState, string | undefined]>([
  ['off', { name: 'idle' }, undefined],
  ['ended', { name: 'idle', ended: 'The target stopped or changed.' }, 'The target stopped or changed.'],
  ['starting', { name: 'starting', processor: 'main' }, 'Starting the measurement…'],
  ['failed', { name: 'failed', reason: 'no.' }, 'The measurement failed: no.'],
  ['no window yet', measuring(), 'Measuring…'],
  [
    'another release',
    measuring(made([], { release: 'other' })),
    'The target runs another release than the one shown here.',
  ],
  [
    'an image nothing knows',
    measuring(made([], { release: undefined })),
    'The image that runs is not a known release: its code cannot be placed.',
  ],
  [
    'nothing ran',
    measuring(made([])),
    'Nothing of the firmware ran in the last second. Only the main processor is measured.',
  ],
  [
    'what ran',
    measuring(made([ran(1)], { unidentified: { addresses: 2 } })),
    '1 function of the main processor ran in the last second. What ran in the 3 seconds before is still shown. Only the main processor is measured.',
  ],
])('says what is so: %s', (_name, state, text) => {
  expect(runningStatus(state, 'demo')?.text).toBe(text);
});
