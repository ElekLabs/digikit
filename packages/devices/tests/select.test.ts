import { describe, expect, test } from 'vitest';
import { selectDevices } from '../src/select.ts';

const docs = [
  { device: { short: 'a' }, capabilities: { dsp: 'sharc' }, patch_sets: { emulator: ['core/health', 'x'] } },
  { device: { short: 'b' }, capabilities: { dsp: 'none' }, patch_sets: { emulator: ['x'] } },
  { capabilities: { dsp: 'sharc' } },
];

describe('selectDevices', () => {
  test('is selects the devices whose value equals', () => {
    expect(selectDevices(docs, { where: 'capabilities.dsp', is: 'sharc' }, 'rec')).toEqual(['a']);
  });

  test('contains selects the devices whose list holds the element', () => {
    expect(selectDevices(docs, { where: 'patch_sets.emulator', contains: 'core/health' }, 'rec')).toEqual(['a']);
  });

  test('no match is an error naming the owner', () => {
    expect(() => selectDevices(docs, { where: 'capabilities.dsp', is: 'nowhere' }, 'rec.ts')).toThrow(
      /rec\.ts.*matches no device/,
    );
  });

  test('an unknown path is an error', () => {
    expect(() => selectDevices(docs, { where: 'nope.here', is: 'x' }, 'rec')).toThrow(/no devices\/\*\.toml has/);
  });
});
