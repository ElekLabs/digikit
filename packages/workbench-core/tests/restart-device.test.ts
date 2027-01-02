import { afterEach, expect, test, vi } from 'vitest';
import type { DkSession } from '@digi/dk-session';
import { BOOT_LEVEL } from '@digi/dk-session/gen_host_dir';
import { restartDevice } from '../src/modules/dktransfer.ts';

afterEach(() => void vi.useRealTimers());

const fakeSession = (waitForRestart: (o: unknown) => Promise<{ name: string }[]>, after: object = {}) => {
  const calls: string[] = [];
  let infos = 0;
  const s = {
    info: async () => (
      calls.push('info'),
      { runtime: 0x205, card_read_only: false, image_id: 'aa', boot: { sequence: 3 }, ...(infos++ ? after : {}) }
    ),
    restart: async () => void calls.push('restart'),
    waitForRestart: async (o: unknown) => (calls.push('waitForRestart'), waitForRestart(o)),
  } as unknown as DkSession;
  return { s, calls };
};

test('restartDevice: RESTART, then one waitForRestart on the session clock, no timer of its own', async () => {
  vi.useFakeTimers(); // a setTimeout in restartDevice would hang the test: nothing advances the timers
  const seen: unknown[] = [];
  const { s, calls } = fakeSession(async (o) => (seen.push(o), [{ name: 'a' }, { name: 'b' }]));
  const events: { event: string }[] = [];
  const stillBooting = () => false;
  const out = await restartDevice(s, (e) => events.push(e), {
    bootTimeoutMs: 123,
    loadedTimeoutMs: 456,
    stillBooting,
  });
  expect(out).toEqual({ loaded: ['a', 'b'], modules: [{ name: 'a' }, { name: 'b' }] });
  expect(calls).toEqual(['info', 'restart', 'waitForRestart', 'info']);
  expect(events.map((e) => e.event)).toEqual(['restart', 'wait', 'done']);
  expect(seen).toEqual([
    { timeoutMs: 123, loadedTimeoutMs: 456, stillBooting, requireBootEvidence: true, bootBefore: { sequence: 3 } },
  ]);
  expect(vi.getTimerCount()).toBe(0);
});

test('restartDevice: a refused or failed wait passes the error on without a done event', async () => {
  const { s } = fakeSession(async () => {
    throw new Error('no new boot');
  });
  const events: { event: string }[] = [];
  await expect(restartDevice(s, (e) => events.push(e as { event: string }))).rejects.toThrow('no new boot');
  expect(events.map((e) => e.event)).toEqual(['restart', 'wait']);
});

test('restartDevice: the wait requires a changed boot report; a never-moving report fails with the reason', async () => {
  const { s } = fakeSession(async (o) => {
    expect(o).toMatchObject({ requireBootEvidence: true, bootBefore: { sequence: 3 } });
    throw new Error('no new boot within 90 s (the boot report did not change)');
  });
  await expect(restartDevice(s)).rejects.toThrow(/boot report did not change/);
});

test('restartDevice: an old image that answers after the restart fails', async () => {
  const { s } = fakeSession(async () => [], { image_id: 'bb' });
  await expect(restartDevice(s)).rejects.toThrow(/image bb, expected aa/);
});

test('restartDevice: the caller can name the expected image and runtime', async () => {
  const ok = fakeSession(async () => [], { image_id: 'cc', runtime: 0x206 });
  await restartDevice(ok.s, undefined, { expect: { imageId: 'cc', runtime: 0x206 } });
  const old = fakeSession(async () => [], { image_id: 'cc', runtime: 0x205 });
  await expect(restartDevice(old.s, undefined, { expect: { imageId: 'cc', runtime: 0x206 } })).rejects.toThrow(
    /runtime/,
  );
});

test('restartDevice: a CORE ONLY device is not restarted, and the answer says why', async () => {
  const calls: string[] = [];
  const s = {
    info: async () => ({ runtime: 0x205, card_read_only: false, boot: { reason: BOOT_LEVEL.SAFE_CORE_ONLY } }),
    restart: async () => void calls.push('restart'),
  } as unknown as DkSession;
  await expect(restartDevice(s)).rejects.toThrow('The device shows CORE ONLY');
  expect(calls).toEqual([]);
});
