import { describe, expect, test } from 'vitest';
import { narrowToDigiDevice } from '../src/digi-device.ts';

describe('narrowToDigiDevice', () => {
  test('keeps the list when DIGI_DEVICE is unset or empty', () => {
    expect(narrowToDigiDevice(['dt2', 'dn2'], {})).toEqual(['dt2', 'dn2']);
    expect(narrowToDigiDevice(['dt2', 'dn2'], { DIGI_DEVICE: '' })).toEqual(['dt2', 'dn2']);
  });

  test('keeps only the named device, or nothing when the list lacks it', () => {
    expect(narrowToDigiDevice(['dt2', 'dn2'], { DIGI_DEVICE: 'dn2' })).toEqual(['dn2']);
    expect(narrowToDigiDevice(['dt2'], { DIGI_DEVICE: 'st' })).toEqual([]);
  });

  test('rejects an unknown device', () => {
    expect(() => narrowToDigiDevice(['dt2'], { DIGI_DEVICE: 'xx' })).toThrow(
      /DIGI_DEVICE must be one of dt2, dn2, st, got 'xx'/,
    );
  });
});
