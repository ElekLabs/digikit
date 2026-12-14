import { describe, expect, it } from 'vitest';
import type { Session } from '../src/device/index.ts';
import { DaemonOwner, daemonPolicy } from '../src/device/daemon-owner.ts';
import { KEPT_TEST_ENV } from '../src/dev/kept-test.ts';

describe('daemon policy', () => {
  it('is fresh unless kept was chosen explicitly', () => {
    expect(daemonPolicy({})).toBe('fresh');
    expect(daemonPolicy({ [KEPT_TEST_ENV]: '0' })).toBe('fresh');
    expect(daemonPolicy({ [KEPT_TEST_ENV]: '1' })).toBe('kept');
  });

  it('lets a kept daemon go by detach and an owned one by close', async () => {
    const calls: string[] = [];
    const session = {
      detach: async () => void calls.push('detach'),
      close: async () => void calls.push('close'),
    } as unknown as Session;
    await new DaemonOwner('kept').release(session);
    await new DaemonOwner('fresh').release(session);
    expect(calls).toEqual(['detach', 'close']);
  });
});
