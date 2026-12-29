import { describe, expect, it } from 'vitest';
import { DkSession } from '@digi/dk-session';
import { FakeDevice } from '@digi/test-support/fakedevice';

describe('the change number of RELOAD_STATE', () => {
  it('gives the number and the block clock, and moves with a live load', async () => {
    const device = new FakeDevice();
    device.blocks = 1500;
    const session = new DkSession(device);
    expect(await session.changes()).toEqual({ modules: 0, blocks: 1500 });
    await session.loadAndWait('modules/a.dkm');
    expect(await session.changes()).toEqual({ modules: 1, blocks: 1500 });
  });
});
