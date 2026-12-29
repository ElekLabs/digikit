// The devices of a device test record, resolved from the device data (device-tests.mjs).
import { describe, expect, it } from 'vitest';
import { fileDevices, recordDevices } from '../device-tests.mjs';

describe('capability-selected record devices', () => {
  const selector = { where: 'patch_sets.emulator', contains: 'core/health' };
  it('resolves a selector through the device data and keeps a list as written', () => {
    expect(recordDevices(selector)).toEqual(['dt2', 'dn2', 'st']);
    expect(recordDevices(['dn2'])).toEqual(['dn2']);
    expect(recordDevices(undefined)).toBeUndefined();
  });

  it('resolves a `contains` selector over a list in the device data', () => {
    expect(recordDevices({ where: 'patch_sets.emulator', contains: 'core/health' })).toEqual(['dt2', 'dn2', 'st']);
    expect(recordDevices({ where: 'patch_sets.emulator', contains: 'core/dyndsp' })).toEqual(['dt2', 'dn2']);
  });

  it('refuses a malformed or empty selector, naming the record file and the selector', () => {
    const bad = (devices) => () => fileDevices('rec.device.test.ts', [{ files: ['rec.device.test.ts'], devices }]);
    expect(bad({ where: 'capabilities.dsp' })).toThrow(
      /rec\.device\.test\.ts.*"where":"capabilities\.dsp".*string `is`/,
    );
    expect(bad({ where: 'capabilities.dsp', is: 3 })).toThrow(/string `is`/);
    expect(bad({ where: 'patch_sets.emulator', contains: 3 })).toThrow(/string `contains`/);
    expect(bad({ where: 'patch_sets.emulator', is: 'x', contains: 'y' })).toThrow(/both `is` and `contains`/);
    expect(bad({ where: 'patch_sets.emulator', contains: 'core/nowhere' })).toThrow(
      /rec\.device\.test\.ts.*"contains":"core\/nowhere".*matches no device/,
    );
    expect(bad({ where: 'capabilities.no_such_key', is: 'sharc' })).toThrow(
      /rec\.device\.test\.ts.*no_such_key.*no devices\/\*\.toml has/,
    );
    expect(bad({ where: 'capabilities.dsp', is: 'nowhere' })).toThrow(
      /rec\.device\.test\.ts.*"is":"nowhere".*matches no device/,
    );
  });
});
