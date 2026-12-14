// The pure steps of the layout (apps/desktop/ui/src/layout/dock-layout.ts).
import { describe, expect, test } from 'vitest';
import { DOCK_MIN_PX } from '../../src/layout/dock-core.ts';
import {
  INSPECTOR_MAX_PX,
  INSPECTOR_MIN_PX,
  builtInLayout,
  clampInspectorIn,
  inspectorMax,
  closePane,
  parseLayout,
  setPane,
  show,
  split,
  type Layout,
} from '../../src/layout/dock-layout.ts';

const base = (): Layout => builtInLayout(true);
const two = (): Layout => ({ ...base(), dock: { ...base().dock, panes: ['Scope', 'Log'] } });

describe('a layout that comes from outside', () => {
  test('a layout of this version survives JSON unchanged', () => {
    const layout: Layout = {
      version: 1,
      dock: { open: true, height: 300, panes: ['Scope', 'Performance'], split: 0.4 },
      inspector: { open: false, tab: 'profile', width: 360 },
    };
    expect(parseLayout(JSON.parse(JSON.stringify(layout)))).toEqual(layout);
  });

  test('numbers are clamped, an unknown tab and instrument are dropped, a repeated pane shows once', () => {
    const parsed = parseLayout({
      version: 1,
      dock: { open: true, height: 5, panes: ['Log', 'Log', 'Radar', 'Scope'], split: 3 },
      inspector: { open: true, tab: 'metrics', width: 99999 },
    });
    expect(parsed?.dock).toEqual({ open: true, height: DOCK_MIN_PX, panes: ['Log', 'Scope'], split: 0.8 });
    expect(parsed?.inspector).toEqual({ open: true, tab: 'memory', width: INSPECTOR_MAX_PX });
    expect(parseLayout({ ...parsed, inspector: { open: true, tab: 'memory', width: 1 } })?.inspector.width).toBe(
      INSPECTOR_MIN_PX,
    );
  });

  test('what is not a layout of this version gives none', () => {
    for (const bad of [
      null,
      'text',
      [],
      {},
      { version: 2, dock: base().dock, inspector: base().inspector },
      { version: 1, dock: { ...base().dock, panes: [] }, inspector: base().inspector },
      { version: 1, dock: { ...base().dock, open: 'yes' }, inspector: base().inspector },
      { version: 1, dock: base().dock },
    ])
      expect(parseLayout(bad)).toBeUndefined();
  });
});

describe('the steps', () => {
  test('showing an instrument opens the dock and takes the only pane, or the second of two', () => {
    expect(show(base(), 'Scope').dock).toMatchObject({ open: true, panes: ['Scope'] });
    expect(show(two(), 'Performance').dock.panes).toEqual(['Scope', 'Performance']);
    // one a pane has already: the panes stay
    expect(show(two(), 'Scope').dock).toMatchObject({ open: true, panes: ['Scope', 'Log'] });
  });

  test('a split adds a pane with an instrument no pane has, and two panes stay two', () => {
    expect(split(base()).dock.panes).toEqual(['Log', 'Scope']);
    expect(split(two()).dock.panes).toEqual(['Scope', 'Log']);
    expect(split(split(base()))).toEqual(split(base()));
  });

  test('closing a pane keeps the other; closing the only pane closes the dock and remembers the instrument', () => {
    expect(closePane(two(), 0).dock.panes).toEqual(['Log']);
    const closed = closePane(show(base(), 'Spectrum'), 0);
    expect(closed.dock).toMatchObject({ open: false, panes: ['Spectrum'] });
    expect(closePane(two(), 5)).toEqual(two());
  });

  test('a pane takes another instrument; one the other pane has swaps places', () => {
    expect(setPane(two(), 1, 'Spectrum').dock.panes).toEqual(['Scope', 'Spectrum']);
    expect(setPane(two(), 0, 'Log').dock.panes).toEqual(['Log', 'Scope']);
    expect(setPane(two(), 0, 'Scope')).toEqual(two());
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
