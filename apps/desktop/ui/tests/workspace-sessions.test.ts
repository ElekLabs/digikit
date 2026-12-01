import type { SavedSession } from '@digi/workbench-core/host/session.ts';
import { memoryKeyValue } from '@digi/workbench-core/storage.ts';
import { createRoot } from 'solid-js';
import { expect, test, vi } from 'vitest';
import { createWorkspaceSessions } from '../src/workspace-sessions';

const saved = (root: string, name = root): SavedSession => ({ root, document: { name } }) as unknown as SavedSession;

function setup() {
  const storage = memoryKeyValue();
  const host = { open: vi.fn(async (root: string) => saved(root)), slotRoot: vi.fn(async () => '/state/unsaved') };
  const sessions = createRoot(() => createWorkspaceSessions({ storage, host }));
  return { storage, host, sessions };
}

test('recents keep the newest eight without repeats, and the unsaved slot is the last session but no recent', async () => {
  const { sessions, storage } = setup();
  await sessions.ready;
  for (let i = 0; i < 10; i++) sessions.note(saved(`/s/${i}`));
  sessions.note(saved('/s/5'));
  expect(sessions.recent().map((r) => r.root)).toEqual([
    '/s/5',
    '/s/9',
    '/s/8',
    '/s/7',
    '/s/6',
    '/s/4',
    '/s/3',
    '/s/2',
  ]);
  sessions.note(saved('/state/unsaved'));
  expect(sessions.recent()[0]!.root).toBe('/s/5');
  expect(storage.get('digikit.sessions.last')).toBe('/state/unsaved');
  expect(sessions.isSlot('/state/unsaved')).toBe(true);
});

test('the last session is read from its folder; a folder that is gone is forgotten; Close clears it', async () => {
  const { sessions, storage, host } = setup();
  expect(await sessions.loadLast()).toBeUndefined();
  sessions.note(saved('/s/a'));
  expect((await sessions.loadLast())?.root).toBe('/s/a');
  host.open.mockRejectedValueOnce(new Error('gone'));
  expect(await sessions.loadLast()).toBeUndefined();
  expect(storage.get('digikit.sessions.last')).toBeNull();
  sessions.note(saved('/s/b'));
  sessions.clearLast();
  expect(await sessions.loadLast()).toBeUndefined();
});
