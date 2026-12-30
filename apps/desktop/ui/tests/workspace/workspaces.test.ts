import type { SavedWorkspace } from '@digi/workbench-core/host/workspace.ts';
import { memoryKeyValue } from '@digi/workbench-core/storage.ts';
import { createRoot } from 'solid-js';
import { expect, test, vi } from 'vitest';
import { createWorkspaces } from '../../src/workspace/workspaces';

const saved = (root: string, name = root): SavedWorkspace =>
  ({ root, document: { name, firmware: { device: 'x' } } }) as unknown as SavedWorkspace;

function setup() {
  const storage = memoryKeyValue();
  const host = { open: vi.fn(async (root: string) => saved(root)), slotRoot: vi.fn(async () => '/state/unsaved') };
  const workspaces = createRoot(() => createWorkspaces({ storage, host }));
  return { storage, host, workspaces };
}

test('recents keep the newest eight without repeats, and the unsaved slot is the last workspace but no recent', async () => {
  const { workspaces, storage } = setup();
  await workspaces.ready;
  for (let i = 0; i < 10; i++) workspaces.note(saved(`/s/${i}`));
  workspaces.note(saved('/s/5'));
  expect(workspaces.recent().map((r) => r.root)).toEqual([
    '/s/5',
    '/s/9',
    '/s/8',
    '/s/7',
    '/s/6',
    '/s/4',
    '/s/3',
    '/s/2',
  ]);
  workspaces.note(saved('/state/unsaved'));
  expect(workspaces.recent()[0]!.root).toBe('/s/5');
  expect(storage.get('digikit.workspaces.last')).toBe('/state/unsaved');
  expect(workspaces.isSlot('/state/unsaved')).toBe(true);
});

test('the last workspace is read from its folder; a folder that is gone is forgotten; Close clears it', async () => {
  const { workspaces, storage, host } = setup();
  expect(await workspaces.loadLast()).toBeUndefined();
  workspaces.note(saved('/s/a'));
  expect((await workspaces.loadLast())?.root).toBe('/s/a');
  host.open.mockRejectedValueOnce(new Error('gone'));
  expect(await workspaces.loadLast()).toBeUndefined();
  expect(storage.get('digikit.workspaces.last')).toBeNull();
  workspaces.note(saved('/s/b'));
  workspaces.clearLast();
  expect(await workspaces.loadLast()).toBeUndefined();
});

test('the keys of the older name move to the new ones once and are gone', async () => {
  const storage = memoryKeyValue({
    'digikit.sessions.recent': JSON.stringify([{ root: '/s/old', name: 'Old' }]),
    'digikit.sessions.last': '/s/old',
    'digikit.workspaces.last': '/s/new',
  });
  const host = { open: vi.fn(async (root: string) => saved(root)), slotRoot: vi.fn(async () => '/state/unsaved') };
  const workspaces = createRoot(() => createWorkspaces({ storage, host }));
  expect(workspaces.recent()).toEqual([{ root: '/s/old', name: 'Old' }]);
  expect((await workspaces.loadLast())?.root).toBe('/s/new');
  expect(storage.get('digikit.sessions.recent')).toBeNull();
  expect(storage.get('digikit.sessions.last')).toBeNull();
});
