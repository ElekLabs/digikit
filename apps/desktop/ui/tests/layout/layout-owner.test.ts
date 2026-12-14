// The dock owner on a profile storage (apps/desktop/ui/src/dock.ts).
import { describe, expect, test } from 'vitest';
import { memoryKeyValue } from '@digi/workbench-core/storage.ts';
import { DOCK_MIN_PX } from '../../src/layout/dock-core.ts';
import { createLayout } from '../../src/layout/layout.ts';
import {
  INSPECTOR_MAX_PX,
  INSPECTOR_MIN_PX,
  SPLIT_MAX,
  SPLIT_MIN,
  builtInLayout,
} from '../../src/layout/dock-layout.ts';

describe('the dock', () => {
  test('it starts closed with the Log; the toggle opens and closes it, keeping the panes', () => {
    const dock = createLayout(memoryKeyValue());
    expect([dock.open(), dock.panes()]).toEqual([false, ['Log']]);
    dock.show('Scope');
    dock.toggle();
    expect(dock.open()).toBe(false);
    dock.toggle();
    expect(dock.shows('Scope')).toBe(true);
    expect(dock.shows('Log')).toBe(false);
  });

  test('a split gives two panes; the picker and the close button change them; the last close closes the dock', () => {
    const dock = createLayout(memoryKeyValue());
    dock.show('Scope');
    dock.split();
    expect(dock.panes()).toEqual(['Scope', 'Spectrum']);
    dock.setPane(1, 'Log');
    expect(dock.panes()).toEqual(['Scope', 'Log']);
    dock.closePane(0);
    expect(dock.panes()).toEqual(['Log']);
    dock.closePane(0);
    expect(dock.open()).toBe(false);
  });

  test('the height keeps its minimum, the split its range, the inspector width its range', () => {
    const dock = createLayout(memoryKeyValue());
    dock.setHeight(10);
    expect(dock.height()).toBe(DOCK_MIN_PX);
    dock.setHeight(333.4);
    expect(dock.height()).toBe(333);
    dock.setHeight(undefined);
    expect(dock.height()).toBeUndefined();
    dock.setSplit(0.01);
    expect(dock.splitRatio()).toBe(SPLIT_MIN);
    dock.setSplit(7);
    expect(dock.splitRatio()).toBe(SPLIT_MAX);
    dock.setInspectorWidth(10);
    expect(dock.inspectorWidth()).toBe(INSPECTOR_MIN_PX);
    dock.setInspectorWidth(5000);
    expect(dock.inspectorWidth()).toBe(INSPECTOR_MAX_PX);
  });

  test('the inspector opens by the window width at first, then keeps what the user chose', () => {
    expect(createLayout(memoryKeyValue(), { wide: false }).inspectorOpen()).toBe(false);
    expect(createLayout(memoryKeyValue(), { wide: true }).inspectorOpen()).toBe(true);
    const storage = memoryKeyValue();
    const first = createLayout(storage, { wide: false });
    first.toggleInspector();
    first.setInspectorTab('profile');
    const next = createLayout(storage, { wide: false });
    expect([next.inspectorOpen(), next.inspectorTab()]).toEqual([true, 'profile']);
  });

  test('layout() is a plain value that apply() takes back; a value that is not a layout changes nothing', () => {
    const one = createLayout(memoryKeyValue());
    one.show('Spectrum');
    one.split();
    one.setHeight(300);
    one.setInspectorWidth(360);
    const saved = JSON.parse(JSON.stringify(one.layout()));
    const other = createLayout(memoryKeyValue());
    expect(other.apply(saved)).toBe(true);
    expect(other.layout()).toEqual(one.layout());
    expect(other.apply({ version: 9 })).toBe(false);
    expect(other.layout()).toEqual(one.layout());
  });

  test('the app default is used by a new profile and by Reset; without one the built-in layout is', () => {
    const storage = memoryKeyValue();
    const dock = createLayout(storage, { wide: true });
    dock.reset();
    expect(dock.layout()).toEqual(builtInLayout(true));
    dock.show('Performance');
    dock.setHeight(400);
    dock.saveDefault();
    dock.show('Log');
    dock.reset();
    expect(dock.panes()).toEqual(['Performance']);
    expect(dock.height()).toBe(400);
    // a profile that never had a layout starts from the default
    const fresh = memoryKeyValue({ 'digikit.layoutDefault': storage.get('digikit.layoutDefault')! });
    expect(createLayout(fresh).panes()).toEqual(['Performance']);
  });

  test('the sidebar is global: it persists apart from the layout, and a layout, a default or a reset leaves it', () => {
    const storage = memoryKeyValue();
    const layout = createLayout(storage);
    expect(layout.sidebarOpen()).toBe(true);
    layout.toggleSidebar();
    expect(layout.sidebarOpen()).toBe(false);
    expect(createLayout(storage).sidebarOpen()).toBe(false);
    expect(JSON.stringify(layout.layout())).not.toContain('sidebar');
    const open = createLayout(memoryKeyValue());
    layout.apply(open.layout());
    layout.reset();
    expect(layout.sidebarOpen()).toBe(false);
    layout.setSidebarOpen(true);
    expect(createLayout(storage).sidebarOpen()).toBe(true);
  });
});
