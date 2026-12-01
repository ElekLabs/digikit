import { expect, test, vi } from 'vitest';
import { modulesLoaded } from '../src/emulator/modules-loaded';

test('the states are read only after the runtime logs that it is ready', async () => {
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
  const result = modulesLoaded(session, events);
  await vi.waitFor(() => expect(events.untilFwReady).toHaveBeenCalled());
  expect(events.listen).toHaveBeenCalledWith({ fromBoot: true });
  expect(session.loadStates).not.toHaveBeenCalled();
  ready();
  expect(await result).toBe(states);
  expect(order).toEqual(['listen', 'ready', 'states']);
});
