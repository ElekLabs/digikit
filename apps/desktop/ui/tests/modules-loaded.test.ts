import { expect, test, vi } from 'vitest';
import { BOOT_RESULT_LOADING, wallClock } from '@digi/dk-session';
import { firmwareReady, modulesLoaded } from '../src/emulator/modules-loaded';

test('the firmware is ready only after the runtime logs that it is', async () => {
  const order: string[] = [];
  let ready!: () => void;
  const events = {
    listen: vi.fn(async () => void order.push('listen')),
    untilFwReady: vi.fn(
      () => new Promise<never>((resolve) => (ready = () => (order.push('ready'), resolve({} as never)))),
    ),
  };
  const states = [{ index: 0, name: 'a.dkm', state: 'ACTIVE' as const, result: 0, detail: [0, 0] as [number, number] }];
  const session = { loadStates: vi.fn(async () => (order.push('states'), states)) };
  const result = firmwareReady(session, events);
  await vi.waitFor(() => expect(events.untilFwReady).toHaveBeenCalled());
  expect(events.listen).toHaveBeenCalledWith({ fromBoot: true });
  expect(session.loadStates).not.toHaveBeenCalled();
  ready();
  expect(await result).toBe(states);
  expect(order).toEqual(['listen', 'ready', 'states']);
});

test('the states are read only once the boot report has no module still loading', async () => {
  const infos = [{}, { boot: { results: [BOOT_RESULT_LOADING] } }, { boot: { results: [0] } }];
  const order: string[] = [];
  const states = [{ index: 0, name: 'a.dkm', state: 'ACTIVE' as const, result: 0, detail: [0, 0] as [number, number] }];
  const session = {
    clock: { ...wallClock, pause: async () => {} },
    info: vi.fn(async () => (order.push('info'), infos.shift() as never)),
    loadStates: vi.fn(async () => (order.push('states'), states)),
  };
  expect(await modulesLoaded(session)).toBe(states);
  expect(order).toEqual(['info', 'info', 'info', 'states']);
});
