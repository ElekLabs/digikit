import { describe, expect, it } from 'vitest';
import { DaemonOwner, daemonPolicy } from '../src/rig/daemon-owner.ts';
import { KEPT_TEST_ENV } from '../src/dev/kept-test.ts';

describe('daemon policy', () => {
  it('is fresh unless kept was chosen explicitly', () => {
    expect(daemonPolicy({})).toBe('fresh');
    expect(daemonPolicy({ [KEPT_TEST_ENV]: '0' })).toBe('fresh');
    expect(daemonPolicy({ [KEPT_TEST_ENV]: '1' })).toBe('kept');
  });

  it('gives a fresh owner its own claim, never the kept daemon directory', () => {
    const claim = { dir: '/x', snapshotDir: '/x/s', release() {} };
    const owner = new DaemonOwner('fresh');
    expect(owner.kept).toBe(false);
    expect(owner.claim({ device: 'dn2' }, () => claim)).toBe(claim);
    expect(owner.claim({ device: 'dn2' }, undefined)).toBeUndefined();
  });
});
