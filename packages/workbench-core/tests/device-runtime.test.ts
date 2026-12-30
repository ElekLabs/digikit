import { describe, expect, it } from 'vitest';
import { deviceRuntime } from '../src/modules/device-runtime.ts';

const core = { runtime: 0x1507, svc_abi: 1, fw_id: 'f00d' };

describe('what modules and services are judged by', () => {
  it('is the version and ABI of the system package when it says them', () => {
    const info = { ...core, package: { runtime: 0x1508, svcAbi: 2, table: { major: 5, minor: 13 } } };
    expect(deviceRuntime(info)).toEqual({ version: 0x1508, fingerprint: 2, fw: 'f00d' });
  });

  it('is what INFO says when the package is older than that answer', () => {
    expect(deviceRuntime({ ...core, package: null })).toEqual({ version: 0x1507, fingerprint: 1, fw: 'f00d' });
  });
});
