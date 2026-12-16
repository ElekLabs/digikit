// A preview state that comes from the address is not trusted: an unknown `?dev=` value is an error, not a read that works.
import { expect, test, vi } from 'vitest';

test('a device state the preview does not know fails the read and names it', async () => {
  vi.stubGlobal('location', { search: '' });
  const { deviceRead, sim } = await import('../../preview/sim.ts');
  Reflect.set(sim, 'dev', 'later');
  await expect(deviceRead(() => Promise.reject(new Error('no session')))).rejects.toThrow('dev=later');
});
