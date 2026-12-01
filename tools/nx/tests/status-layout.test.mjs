// The page's pure layout logic (tools/nx/status/web/layout.js): row packing, stacked series, ticks, lane choice.
import { describe, expect, it } from 'vitest';
import {
  compareTasks,
  duration,
  laneColorIndex,
  laneOrder,
  laneProgress,
  laneRows,
  lastPassMap,
  longestTasks,
  overRatio,
  packRows,
  rollingMean,
  shortTarget,
  slotProgress,
  smoothSamples,
  spreadLabels,
  stackSeries,
  stackStable,
  ticks,
  timeScale,
  smoothWindowMs,
  tickStep,
  valuesAt,
  visibleLanes,
  windowOptions,
} from '../status/web/layout.js';

describe('page layout', () => {
  it('packs overlapping bars into sub-rows and reuses a row once its bar ended', () => {
    const task = (id, start, end) => ({ id, start, end });
    const { tasks, rows } = packRows(
      [task('c', 9000, 12_000), task('a', 0, 5000), task('b', 1000, 8000), task('open', 20_000)],
      30_000,
    );
    expect(Object.fromEntries(tasks.map((t) => [t.id, t.row]))).toEqual({ a: 0, b: 1, c: 0, open: 0 });
    expect(rows).toBe(2);
    expect(packRows([], 0).rows).toBe(1);
  });

  it('scales times into the plot and clamps outside the window', () => {
    const x = timeScale(1000, 2000, 10, 100);
    expect([x(1000), x(1500), x(2000), x(0), x(9999)]).toEqual([10, 60, 110, 10, 110]);
  });

  it('stacks lane cpu with the busiest lane at the bottom and drops idle lanes', () => {
    const layers = stackSeries([
      { at: 1, laneCpu: { a: 1, b: 3, c: 0 } },
      { at: 2, laneCpu: { a: 2, b: 3 } },
    ]);
    expect(layers.map((l) => l.lane)).toEqual(['b', 'a']);
    expect(layers[0].points).toEqual([
      { x: 1, y0: 0, y1: 3 },
      { x: 2, y0: 0, y1: 3 },
    ]);
    expect(layers[1].points).toEqual([
      { x: 1, y0: 3, y1: 4 },
      { x: 2, y0: 3, y1: 5 },
    ]);
  });

  it('places ticks on the local clock inside the window', () => {
    const from = new Date(2026, 11, 1, 20, 3).getTime();
    const to = new Date(2026, 11, 1, 20, 21).getTime();
    expect(ticks(from, to, 5).map((t) => new Date(t).getMinutes())).toEqual([5, 10, 15, 20]);
  });

  it('shows lanes with tasks or sessions, busiest first', () => {
    const lanes = [
      { lane: 'idle', sessions: [] },
      { lane: 'few', sessions: [] },
      { lane: 'many', sessions: [] },
      { lane: 'chat', sessions: [{ pid: 1 }] },
    ];
    const tasks = [{ lane: 'few' }, { lane: 'many' }, { lane: 'many' }];
    expect(visibleLanes(lanes, tasks).map((l) => l.lane)).toEqual(['many', 'few', 'chat']);
  });

  it('formats durations and slot progress', () => {
    expect([duration(5), duration(65), duration(3700)]).toEqual(['5s', '1m05s', '1h01m']);
    expect(slotProgress({ ageS: 50, lastPassS: 100 })).toEqual({ fraction: 0.5, known: true });
    expect(slotProgress({ ageS: 500, lastPassS: 100 }).fraction).toBe(1);
    expect(slotProgress({ ageS: 5 }).known).toBe(false);
  });
});

describe('page layout, design pass', () => {
  const task = (id, state, start, end, extra = {}) => ({ id, state, start, end, ...extra });

  it('smooths with a trailing mean and keeps the emulator figures aligned', () => {
    expect(rollingMean([0, 2000, 4000, 20_000], [0, 6, 0, 8], 10_000)).toEqual([0, 3, 2, 8]);
    const samples = [0, 2000, 4000].map((at, i) => ({ at, laneCpu: { a: i * 2 }, emu: { actual: i * 3, budget: 9 } }));
    const out = smoothSamples(samples, 10_000);
    expect(out.map((s) => s.laneCpu.a)).toEqual([0, 1, 2]);
    expect(out.map((s) => s.emu.actual)).toEqual([0, 1.5, 3]);
    expect(out[2].emu.budget).toBe(9);
  });

  it('orders lanes by name with the other processes first, and stacks in that order', () => {
    const order = laneOrder(['/w/b', '', '/w/a', '/w/b']);
    expect(order).toEqual(['', '/w/a', '/w/b']);
    expect([laneColorIndex(order, ''), laneColorIndex(order, '/w/a'), laneColorIndex(order, '/w/b')]).toEqual([
      -1, 0, 1,
    ]);
    const layers = stackStable([{ at: 1, laneCpu: { '/w/b': 1, '': 2, '/w/a': 0 } }], order);
    expect(layers.map((l) => [l.lane, l.points[0].y0, l.points[0].y1])).toEqual([
      ['', 0, 2],
      ['/w/b', 2, 3],
    ]);
  });

  it('spreads direct labels apart inside the plot', () => {
    expect(spreadLabels([10, 11, 12], 10, 0, 100)).toEqual([10, 20, 30]);
    expect(spreadLabels([98, 99, 100], 10, 0, 100)).toEqual([80, 90, 100]);
    expect(spreadLabels([50, 5], 10, 0, 100)).toEqual([50, 5]);
  });

  it('puts running rows first, then one collapsed queue row, then the finished tasks', () => {
    const tasks = [
      task('p:old', 'done', 0, 1000),
      task('p:w1', 'waiting', 5000, undefined),
      task('p:w2', 'waiting', 7000, undefined),
      task('p:run', 'running', 3000, undefined),
      task('p:bad', 'failed', 2500, 2900),
    ];
    const rows = laneRows(tasks, 10_000);
    expect(rows.map((r) => r.kind)).toEqual(['running', 'queue', 'done']);
    expect(rows[1].queue).toEqual({ count: 2, since: 5000, longestMs: 5000 });
    expect(laneRows(tasks, 10_000, true).map((r) => r.kind)).toEqual(['running', 'waiting', 'waiting', 'done']);
    expect(shortTarget('proj:test-device--boot--dn2')).toBe('boot--dn2');
  });

  it('estimates the finish of a lane from the last passes and counts its tasks', () => {
    const tasks = [
      task('a:t1', 'done', 0, 100_000),
      task('a:t2', 'running', 90_000, undefined),
      task('a:t3', 'waiting', 95_000, undefined),
      task('a:t4', 'waiting', 96_000, undefined),
    ];
    const last = new Map([
      ['a:t2', 100],
      ['a:t3', 60],
    ]);
    const p = laneProgress(tasks, 100_000, last);
    expect(p).toMatchObject({ done: 1, running: 1, waiting: 2, total: 4, unknown: 1 });
    expect(p.etaMs).toBe(100_000 + (90 + 60) * 1000);
    expect(laneProgress([task('a:t1', 'done', 0, 1)], 5, new Map()).etaMs).toBeUndefined();
    const map = lastPassMap([task('a:t1', 'done', 0, 100_000, { waitMs: 40_000 })], [{ target: 'a:t9', lastPassS: 7 }]);
    expect([map.get('a:t1'), map.get('a:t9')]).toEqual([60, 7]);
  });

  it('lists the longest tasks, open ones measured to now', () => {
    const tasks = [task('a', 'done', 0, 10), task('b', 'running', 5, undefined), task('c', 'done', 0, 3)];
    expect(longestTasks(tasks, 100, 2).map((t) => t.id)).toEqual(['b', 'a']);
  });

  it('gives the values at an instant for the crosshair', () => {
    const classify = (r) => ({ cls: r === 'b' ? 'budget' : 'other' });
    const samples = [
      { at: 1000, laneCpu: { a: 1 }, cores: 8, busy: 10, emu: { budgeted: 1, actual: 1, budget: 4 }, waiting: [] },
      {
        at: 3000,
        laneCpu: { a: 2 },
        cores: 8,
        busy: 20,
        emu: { budgeted: 2, actual: 1, budget: 4 },
        waiting: [{ reason: 'b' }, {}],
      },
    ];
    const tasks = [task('x', 'running', 2000, undefined), task('w', 'waiting', 1000, undefined)];
    const v = valuesAt(samples, tasks, 2800, 4000, classify);
    expect(v).toMatchObject({ at: 3000, running: 1, waiters: { budget: 1, other: 1 }, laneCpu: { a: 2 } });
    expect(valuesAt([], tasks, 0, 0, classify)).toBeUndefined();
  });
});

describe('time windows', () => {
  it('offers 2 h and 4 h only when the history holds them', () => {
    const min = 60_000;
    expect(windowOptions(10 * min)).toEqual([5, 15, 30, 60]);
    expect(windowOptions(90 * min)).toEqual([5, 15, 30, 60, 120]);
    expect(windowOptions(200 * min)).toEqual([5, 15, 30, 60, 120, 240]);
  });
  it('scales the smoothing and the tick spacing with the window', () => {
    expect([5, 30, 240].map(smoothWindowMs)).toEqual([5000, 10_000, 60_000]);
    expect(smoothWindowMs(135)).toBeGreaterThan(10_000);
    expect(smoothWindowMs(135)).toBeLessThan(60_000);
    expect([5, 15, 30, 60, 120, 240].map(tickStep)).toEqual([1, 2, 5, 10, 20, 30]);
  });
});

describe('timeline sorting', () => {
  const t = (id, state, start, end, extra = {}) => ({ id, state, start, end, ...extra });
  const now = 100_000;
  const tasks = [
    t('a', 'done', 0, 30_000, { waitMs: 10_000 }), // waited 10 s, ran 20 s
    t('b', 'running', 40_000, undefined, { waitMs: 5000 }), // waited 5 s, ran 55 s so far
    t('c', 'waiting', 60_000, undefined), // waiting 40 s
    t('d', 'failed', 10_000, 25_000), // ran 15 s
  ];
  const lastPass = new Map([
    ['a', 10], // ratio 2
    ['b', 100], // ratio 0.55
    ['d', 5], // ratio 3
  ]);
  const order = (key, dir) =>
    [...tasks]
      .sort(compareTasks(key, dir, { now, lastPass }))
      .map((x) => x.id)
      .join('');

  it('orders by state, waiting time, running time, over-last-pass ratio and start, both ways', () => {
    expect(order('state', 'asc')).toBe('bcad');
    expect(order('state', 'desc')).toBe('dacb');
    expect(order('wait', 'desc')).toBe('cabd');
    expect(order('wait', 'asc')).toBe('dbac');
    expect(order('run', 'desc')).toBe('bad' + 'c');
    expect(order('start', 'asc')).toBe('adbc');
    expect(order('start', 'desc')).toBe('cbda');
  });

  it('puts tasks without an earlier pass last in either direction', () => {
    expect(order('over', 'desc')).toBe('dabc');
    expect(order('over', 'asc')).toBe('badc');
    expect(overRatio(tasks[3], now, lastPass)).toBe(3);
    expect(overRatio(tasks[2], now, lastPass)).toBeUndefined();
  });

  it('sorts a lane into one task per row, with the queue collapsed first or expanded in the order', () => {
    const rows = laneRows(tasks, now, false, { key: 'run', dir: 'desc' });
    expect(rows.map((r) => r.kind)).toEqual(['queue', 'running', 'done', 'done']);
    expect(rows.slice(1).map((r) => r.tasks[0].id)).toEqual(['b', 'a', 'd']);
    const open = laneRows(tasks, now, true, { key: 'wait', dir: 'desc' });
    expect(open.map((r) => r.tasks[0].id)).toEqual(['c', 'a', 'b', 'd']);
    expect(laneRows(tasks, now, false, { key: 'state', dir: 'desc' }).map((r) => r.kind)).toEqual([
      'done',
      'done',
      'queue',
      'running',
    ]);
  });
});
