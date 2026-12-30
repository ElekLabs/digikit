import { createRoot, createSignal } from 'solid-js';
import { expect, onTestFinished, test, vi } from 'vitest';
import type { NativeMenuCommand, NativeMenuSpec } from '@digi/workbench-core/host/workspace.ts';
import type { CommandRouter, CommandState } from '../src/commands/command-router';
import { bindNativeMenu } from '../src/commands/native-menu';
import { menuLayout, nativeMenuSpec } from '../src/commands/native-menu-spec';

const router = (states: Record<string, CommandState> = {}): CommandRouter => ({
  state: (id) => states[id] ?? { enabled: true },
  run: vi.fn(),
});

const items = (spec: NativeMenuSpec, title: string) => spec.menus.find((m) => m.title === title)?.items ?? [];

test('the spec carries each item with its state, its check and its accelerator, and the recent list as Open Recent', () => {
  const spec = nativeMenuSpec(
    router({ save: { enabled: false, reason: 'busy' }, sidebar: { enabled: true, checked: false } }),
    [{ name: 'Demo', root: '/work/demo' }],
  );
  expect(spec.menus.map((m) => m.title)).toEqual(Object.keys(menuLayout));
  const file = items(spec, 'File');
  expect(file.find((e) => e.kind === 'item' && e.id === 'save')).toEqual({
    kind: 'item',
    id: 'save',
    label: 'Save',
    accelerator: 'CmdOrCtrl+S',
    enabled: false,
  });
  expect(file.find((e) => e.kind === 'submenu')).toEqual({
    kind: 'submenu',
    label: 'Open Recent',
    enabled: true,
    // a recent entry has no accelerator: Open's key opens the picker
    items: [{ kind: 'item', id: 'open', arg: '/work/demo', label: 'Demo', enabled: true }],
  });
  expect(items(spec, 'View')[0]).toMatchObject({ id: 'sidebar', checked: false, enabled: true });
  expect(items(spec, 'View').find((e) => e.kind === 'item' && e.id === 'reset-layout')).not.toHaveProperty('checked');
});

test('no recent workspaces is one disabled row', () => {
  const recent = items(nativeMenuSpec(router(), []), 'File').find((e) => e.kind === 'submenu');
  expect(recent).toMatchObject({ items: [{ kind: 'item', label: 'No recent workspaces', enabled: false }] });
});

test('a changed state sends a new spec, a click runs its command through the router once, and a stopped binding ignores both', async () => {
  const [saveOn, setSaveOn] = createSignal(false);
  const [recent, setRecent] = createSignal<{ name: string; root: string }[]>([]);
  const sent: NativeMenuSpec[] = [];
  let click: ((command: NativeMenuCommand) => void) | undefined;
  const stop = vi.fn();
  const run = vi.fn();
  const dispose = createRoot((dispose) => {
    bindNativeMenu({
      host: {
        setMenu: async (spec) => void sent.push(spec),
        onMenuCommand: async (receive) => {
          click = receive;
          return stop;
        },
      },
      router: { state: (id) => ({ enabled: id === 'save' ? saveOn() : true }), run },
      recent,
      report: vi.fn(),
    });
    return dispose;
  });
  onTestFinished(dispose);
  await Promise.resolve();
  expect(sent).toHaveLength(1);
  setSaveOn(true);
  expect(sent).toHaveLength(2);
  setSaveOn(true);
  expect(sent).toHaveLength(2);
  setRecent([{ name: 'Demo', root: '/work/demo' }]);
  expect(sent).toHaveLength(3);

  click?.({ id: 'open', arg: '/work/demo' });
  click?.({ id: 'nothing-like-it' });
  expect(run).toHaveBeenCalledExactlyOnceWith('open', '/work/demo');
  dispose();
  expect(stop).toHaveBeenCalledOnce();
  click?.({ id: 'save' });
  expect(run).toHaveBeenCalledOnce();
});
