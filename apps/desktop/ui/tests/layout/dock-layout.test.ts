// The pure steps of the layout (apps/desktop/ui/src/layout/dock-layout.ts).
import { describe, expect, test } from 'vitest';
import { DOCK_MIN_PX } from '../../src/layout/dock-core.ts';
import {
  INSPECTOR_MAX_PX,
  INSPECTOR_MIN_PX,
  builtInLayout,
  clampInspectorIn,
  inspectorMax,
  hide,
  move,
  parseLayout,
  select,
  show,
  split,
  unsplit,
  type Instrument,
  type Layout,
  type Side,
} from '../../src/layout/dock-layout.ts';

const base = (): Layout => builtInLayout(true);
const side = (active: Instrument, ...tabs: Instrument[]): Side => ({ tabs, active });
const withSides = (...sides: Side[]): Layout => ({ ...base(), dock: { ...base().dock, sides } });
const one = (active: Instrument) => side(active, 'Scope', 'Spectrum', 'Performance', 'Log');
const two = () => withSides(side('Scope', 'Scope', 'Spectrum'), side('Log', 'Performance', 'Log'));
const all = () => true;
const noAnalyzer = (i: Instrument) => i !== 'Scope' && i !== 'Spectrum';
const sidesOf = (layout: Layout | undefined) => layout?.dock.sides;
const saved = (dock: object, version = 2) => ({
  version,
  dock: { open: true, split: 0.5, ...dock },
  inspector: base().inspector,
});

describe('a layout that comes from outside', () => {
  test('a layout of this version survives JSON unchanged', () => {
    const layout: Layout = {
      version: 2,
      dock: { open: true, height: 300, sides: two().dock.sides, split: 0.4 },
      inspector: { open: false, tab: 'profile', width: 360 },
    };
    expect(parseLayout(JSON.parse(JSON.stringify(layout)))).toEqual(layout);
  });

  test('numbers are clamped and an unknown tab is dropped', () => {
    const parsed = parseLayout({
      version: 2,
      dock: { open: true, height: 5, sides: two().dock.sides, split: 3 },
      inspector: { open: true, tab: 'metrics', width: 99999 },
    });
    expect(parsed?.dock).toMatchObject({ height: DOCK_MIN_PX, split: 0.8 });
    expect(parsed?.inspector).toEqual({ open: true, tab: 'memory', width: INSPECTOR_MAX_PX });
    expect(parseLayout({ ...parsed, inspector: { open: true, tab: 'memory', width: 1 } })?.inspector.width).toBe(
      INSPECTOR_MIN_PX,
    );
  });

  test('damaged sides are made whole: each instrument once, a missing one on the first side, no empty side', () => {
    const damaged = saved({
      sides: [
        { tabs: ['Log', 'Radar', 'Log'], active: 'Radar' },
        { tabs: ['Log', 'Scope'], active: 'Scope' },
        { tabs: ['Spectrum'], active: 'Spectrum' },
      ],
    });
    expect(sidesOf(parseLayout(damaged))).toEqual([
      side('Spectrum', 'Spectrum', 'Performance', 'Log'),
      side('Scope', 'Scope'),
    ]);
    expect(sidesOf(parseLayout(saved({ sides: [{ tabs: ['Log'], active: 'Log' }, 7] })))).toEqual([one('Log')]);
  });

  test('version 1: one pane becomes one side; of two panes the second goes to the right side', () => {
    expect(sidesOf(parseLayout(saved({ panes: ['Performance'] }, 1)))).toEqual([one('Performance')]);
    const parsed = parseLayout(saved({ panes: ['Log', 'Scope'], height: 300, split: 0.3 }, 1));
    expect(parsed).toEqual({
      version: 2,
      dock: {
        open: true,
        height: 300,
        sides: [side('Log', 'Spectrum', 'Performance', 'Log'), side('Scope', 'Scope')],
        split: 0.3,
      },
      inspector: base().inspector,
    });
  });

  test('what is not a layout gives none', () => {
    for (const bad of [
      null,
      'text',
      [],
      {},
      saved({ sides: base().dock.sides }, 3),
      saved({ sides: [] }),
      saved({ sides: [{ tabs: ['Radar'] }] }),
      saved({ panes: [] }, 1),
      saved({ sides: base().dock.sides, open: 'yes' }),
      { version: 2, dock: base().dock },
    ])
      expect(parseLayout(bad)).toBeUndefined();
  });
});

describe('the steps', () => {
  test('showing an instrument opens the dock and activates it on its side; the other side stays', () => {
    expect(show(base(), 'Scope').dock).toMatchObject({ open: true, sides: [one('Scope')] });
    expect(sidesOf(show(two(), 'Performance'))).toEqual([
      side('Scope', 'Scope', 'Spectrum'),
      side('Performance', 'Performance', 'Log'),
    ]);
    // a tab of the other side is not one to pick
    expect(select(two(), 0, 'Log')).toEqual(two());
  });

  test('a split moves the active tab to the right and leaves its neighbour; two sides stay two', () => {
    const fromEnd = split(base(), all);
    expect(sidesOf(fromEnd)).toEqual([side('Performance', 'Scope', 'Spectrum', 'Performance'), side('Log', 'Log')]);
    expect(split(fromEnd, all)).toEqual(fromEnd);
    expect(sidesOf(split(withSides(one('Spectrum')), all))).toEqual([
      side('Performance', 'Scope', 'Performance', 'Log'),
      side('Spectrum', 'Spectrum'),
    ]);
  });

  test('a split needs an available view on both sides', () => {
    expect(split(base(), (i) => i === 'Log')).toEqual(base());
    expect(split(withSides(one('Scope')), noAnalyzer)).toEqual(withSides(one('Scope')));
    // the neighbour is one that can show
    expect(sidesOf(split(withSides(one('Performance')), (i) => i !== 'Log'))?.[0]?.active).toBe('Spectrum');
  });

  test('a move takes the active tab to the other side, where it shows', () => {
    expect(sidesOf(move(two(), 1, all))).toEqual([
      side('Log', 'Scope', 'Spectrum', 'Log'),
      side('Performance', 'Performance'),
    ]);
    expect(sidesOf(move(two(), 0, all))).toEqual([
      side('Spectrum', 'Spectrum'),
      side('Scope', 'Scope', 'Performance', 'Log'),
    ]);
  });

  test('a move that leaves a side with nothing to show ends the split with the moved tab active', () => {
    const last = withSides(side('Performance', 'Scope', 'Spectrum', 'Performance'), side('Log', 'Log'));
    expect(sidesOf(move(last, 1, all))).toEqual([one('Log')]);
    expect(sidesOf(move(last, 0, noAnalyzer))).toEqual([one('Performance')]);
  });

  test('ending the split gives all tabs to one side, which shows what the left showed', () => {
    expect(sidesOf(unsplit(two()))).toEqual([one('Scope')]);
    expect(unsplit(base())).toEqual(base());
  });

  test('hiding what a side shows ends that side; the only side closes the dock; a hidden tab changes nothing', () => {
    expect(sidesOf(hide(two(), 'Scope'))).toEqual([one('Log')]);
    expect(sidesOf(hide(two(), 'Log'))).toEqual([one('Scope')]);
    expect(hide(two(), 'Spectrum')).toEqual(two());
    const closed = hide(show(base(), 'Spectrum'), 'Spectrum');
    expect(closed.dock).toMatchObject({ open: false, sides: [one('Spectrum')] });
  });
});

describe('the inspector against the window', () => {
  test('at most 40% of the window, within the absolute limits, and the minimum wins in a narrow window', () => {
    expect(inspectorMax(1000)).toBe(400);
    expect(inspectorMax(3000)).toBe(INSPECTOR_MAX_PX);
    expect(inspectorMax(400)).toBe(INSPECTOR_MIN_PX);
    expect(clampInspectorIn(700, 1000)).toBe(400);
    expect(clampInspectorIn(100, 1000)).toBe(INSPECTOR_MIN_PX);
    expect(clampInspectorIn(500, 1600)).toBe(500);
  });
});
