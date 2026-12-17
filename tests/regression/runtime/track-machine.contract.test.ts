// The host contract of `setTrackMachine`: the machine type comes from the module list, the track is 0-based on the wire, and the call ends on SETUP_DONE of its own request.
import { expect, test, vi } from 'vitest';
import { setTrackMachine } from './track-machine.ts';

const rt = (types: number[], status = 0) => {
  const setup = vi.fn(async () => 41);
  const until = vi.fn(async (_kind: string, match?: (e: { fields: Record<string, unknown> }) => boolean) => {
    const e = { fields: { seq: 41, status } };
    if (match && !match(e)) throw new Error('not our request');
    return e;
  });
  const fake = {
    dk: { setup, modules: async () => [{ name: 'test/sine', types }] },
    clock: { now: async () => 0, pause: async () => {} },
    listen: async () => ({ until }),
    session: { options: { device: 'dn2' } },
  };
  return { rt: fake as unknown as Parameters<typeof setTrackMachine>[0], setup, until };
};

test('the first type of the module goes on the 0-based track and the call waits for its SETUP_DONE', async () => {
  const { rt: fake, setup, until } = rt([21, 22]);
  expect(await setTrackMachine(fake, 2)).toBe(21);
  expect(setup).toHaveBeenCalledWith('machine', 1, 21);
  expect(until).toHaveBeenCalledWith('SETUP_DONE', expect.any(Function), expect.anything());
});

test('a module that is not loaded or has no machine type fails before any request', async () => {
  const none = rt([]);
  await expect(setTrackMachine(none.rt, 1)).rejects.toThrow();
  expect(none.setup).not.toHaveBeenCalled();
});
