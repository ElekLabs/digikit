import { describe, expect, it } from 'vitest';
import { deviceRuntime } from '../src/modules/device-runtime.ts';

const core = { runtime: 0x1507, svc_abi: 1, fw_id: 'f00d', safe_mode: false };

describe('what modules and services are judged by', () => {
  it('is the version and ABI of the system package when it says them', () => {
    const info = { ...core, package: { runtime: 0x1508, svcAbi: 2 } };
    expect(deviceRuntime(info)).toEqual({ version: 0x1508, fingerprint: 2, fw: 'f00d' });
  });

  it('is what INFO says when the package is older than that answer', () => {
    expect(deviceRuntime({ ...core, package: null })).toEqual({ version: 0x1507, fingerprint: 1, fw: 'f00d' });
  });

  it('is unknown for a core with the record and a package that does not say', () => {
    expect(deviceRuntime({ ...core, core_name: 'ab', package: null })).toEqual({
      version: null,
      fingerprint: null,
      fw: 'f00d',
    });
  });

  it('is unknown, and not the core, in safe mode with no package to ask', () => {
    expect(deviceRuntime({ ...core, safe_mode: true, package: null })).toEqual({
      version: null,
      fingerprint: null,
      fw: 'f00d',
    });
  });
});
