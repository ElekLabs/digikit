import { afterEach, expect, test, vi } from 'vitest';
import { CAP } from '@digi/dk-session/gen_proto';
import { createFakeSessions, createFakeTransferApp } from '../src/transfer/fake-app.ts';

afterEach(() => void vi.useRealTimers());

test('a module loaded in the device’s own menu shows without the app doing anything that would read for it', async () => {
  vi.useFakeTimers();
  const device = { loaded: [] as { name: string; index: number }[], number: 0 };
  const session = {
    info: async () => ({ port: 'dn2', runtime: 0x001500, caps: 1 << CAP.MODULES }),
    modules: async () => device.loaded,
    changes: async () => ({ modules: device.number, blocks: 0 }),
  };
  const app = createFakeTransferApp({ sessions: createFakeSessions(() => session) });
  app.connection.noteConnection({ type: 'answered', device: { id: 'dn2', name: 'DN2', runtime: '0.21.1' } });
  const stop = app.changes.watch();
  await vi.advanceTimersByTimeAsync(1000);
  await app.backend.refreshInventory();
  expect(app.inventory.modules()).toEqual([]);

  // the device's menu loads a module: the runtime's loader moves the number
  device.loaded = [{ name: 'a/x', index: 0 }];
  device.number++;
  await vi.advanceTimersByTimeAsync(250);
  expect(app.changes.count()).toBe(1);
  // what the sidebar does when the count moves
  await app.backend.refreshInventory();
  expect(app.inventory.modules().map((module) => module.name)).toEqual(['a/x']);
  stop();
});

test('a load between the first inventory read and the first look of the watch is seen', async () => {
  vi.useFakeTimers();
  const device = { loaded: [] as { name: string; index: number }[], number: 0 };
  const session = {
    info: async () => ({ port: 'dn2', runtime: 0x001500, caps: 1 << CAP.MODULES }),
    modules: async () => device.loaded,
    changes: async () => ({ modules: device.number, blocks: 0 }),
  };
  const app = createFakeTransferApp({ sessions: createFakeSessions(() => session) });
  app.connection.noteConnection({ type: 'answered', device: { id: 'dn2', name: 'DN2', runtime: '0.21.1' } });
  const stop = app.changes.watch();
  await app.backend.refreshInventory();
  device.loaded = [{ name: 'a/x', index: 0 }];
  device.number++;
  await vi.advanceTimersByTimeAsync(250);
  expect(app.changes.count()).toBe(1);
  stop();
});
