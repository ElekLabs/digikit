// The page's pure layout logic (tools/nx/status/web/layout.js): row packing, stacked series, ticks, lane choice.
import { describe, expect, it } from 'vitest';
import { duration, packRows, slotProgress, stackSeries, ticks, timeScale, visibleLanes } from '../status/web/layout.js';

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
