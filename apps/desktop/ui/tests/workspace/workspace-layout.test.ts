// The layout of the open workspace (apps/desktop/ui/src/workspace/workspace-layout.ts): page storage per workspace id, on a fake KeyValue.
import { createRoot, createSignal } from 'solid-js';
import { expect, test } from 'vitest';
import { memoryKeyValue } from '@digi/workbench-core/storage.ts';
import { createLayout } from '../../src/layout/layout.ts';
import { bindWorkspaceLayout, layoutKey } from '../../src/workspace/workspace-layout.ts';

function setup() {
  const storage = memoryKeyValue();
  const dock = createLayout(memoryKeyValue());
  const [id, setId] = createSignal<string | undefined>(undefined);
  let owner!: ReturnType<typeof bindWorkspaceLayout>;
  const dispose = createRoot((dispose) => {
    owner = bindWorkspaceLayout({ storage, layout: dock, id });
    return dispose;
  });
  return { storage, dock, setId, owner, dispose };
}

const layoutWith = (instrument: 'Scope' | 'Performance') => {
  const dock = createLayout(memoryKeyValue());
  dock.show(instrument);
  return JSON.stringify(dock.layout());
};

test('an opened workspace takes its stored layout; one with none takes the app default', () => {
  const { storage, dock, setId, dispose } = setup();
  storage.set(layoutKey('a'), layoutWith('Scope'));
  setId('a');
  expect(dock.shows('Scope')).toBe(true);
  dock.saveDefault();
  dock.show('Log');
  setId('b');
  expect(dock.shows('Scope')).toBe(true);
  expect(dock.shows('Log')).toBe(false);
  dispose();
});

test('a change is stored under the open workspace; a layout just read or a default is not written back', () => {
  const { storage, dock, setId, dispose } = setup();
  storage.set(layoutKey('a'), layoutWith('Scope'));
  setId('a');
  setId('b');
  expect(storage.get(layoutKey('b'))).toBeNull();
  dock.show('Performance');
  expect(storage.get(layoutKey('b'))).toBe(JSON.stringify(dock.layout()));
  expect(storage.get(layoutKey('a'))).toBe(layoutWith('Scope'));
  dispose();
});

test('nothing is stored while no workspace is open, and each workspace keeps its own layout', () => {
  const { storage, dock, setId, dispose } = setup();
  dock.show('Scope');
  expect(storage.get(layoutKey('a'))).toBeNull();
  setId('a');
  dock.show('Performance');
  const first = JSON.stringify(dock.layout());
  setId('b');
  dock.setHeight(300);
  setId('a');
  expect(JSON.stringify(dock.layout())).toBe(first);
  dispose();
});

test('a layout that is not valid is the default', () => {
  const { storage, dock, setId, dispose } = setup();
  storage.set(layoutKey('a'), '{');
  setId('a');
  expect(JSON.stringify(dock.layout())).toBe(JSON.stringify(dock.defaultLayout()));
  dispose();
});

test('adopt gives the new id the layout of the old one, and repeating it changes nothing', () => {
  const { storage, dock, setId, owner, dispose } = setup();
  setId('a');
  dock.show('Performance');
  owner.adopt('a', 'b');
  owner.adopt('a', 'b');
  const mine = JSON.stringify(dock.layout());
  expect(storage.get(layoutKey('b'))).toBe(mine);
  setId('b');
  expect(JSON.stringify(dock.layout())).toBe(mine);
  owner.adopt('none', 'c');
  expect(storage.get(layoutKey('c'))).toBeNull();
  dispose();
});

test('the sidebar is not part of a workspace layout: switching workspaces leaves it, and nothing of it is stored per workspace', () => {
  const { storage, dock, setId, owner, dispose } = setup();
  setId('a');
  dock.toggleSidebar();
  dock.show('Scope');
  setId('b');
  expect(dock.sidebarOpen()).toBe(false);
  owner.adopt('a', 'c');
  expect(storage.get(layoutKey('a'))).not.toContain('sidebar');
  expect(storage.get(layoutKey('c'))).toBe(storage.get(layoutKey('a')));
  dispose();
});
