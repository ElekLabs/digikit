// What a device test source pins (tools/nx/device-pins.mjs): the devices, and whether some suite of the file is left unpinned.
import { describe, expect, it } from 'vitest';
import { pinned } from '../device-pins.mjs';

const DEVICES = ['dn2', 'dt2'];

describe('pinned', () => {
  it('one describeOn suite pins its device', () => {
    const { pins, partial } = pinned("describeOn('dt2', () => {});", DEVICES);
    expect([...pins]).toEqual(['dt2']);
    expect(partial).toBe(false);
  });

  it('a pinned and an unpinned rig call are a partial pin', () => {
    const source = "cardRigs('a', {}, () => {});\ncardRigs('b', { devices: ['dn2'] }, () => {});";
    const { pins, partial } = pinned(source, DEVICES);
    expect([...pins]).toEqual(['dn2']);
    expect(partial).toBe(true);
  });

  it('a single pinned rig call is a whole-file pin', () => {
    expect(pinned("cardRigs('a', { devices: ['dn2'] }, () => {});", DEVICES).partial).toBe(false);
  });

  it('a suite nested in a pinned suite inherits its pin', () => {
    const source = "describeOn('dt2', 'x', () => {\n  describe('inner', () => {});\n});";
    expect(pinned(source, DEVICES).partial).toBe(false);
  });

  it('a pin over several lines before the callback counts for its suite', () => {
    const source =
      "cardRigs('a', {}, () => {});\ncardRigs(\n  'b',\n  { hold: true, devices: ['dn2'] },\n  (h) => {},\n);";
    expect(pinned(source, DEVICES).partial).toBe(true);
    expect(pinned(source.split('\n').slice(1).join('\n'), DEVICES).partial).toBe(false);
  });

  it('a device helper is a whole-file pin', () => {
    const { pins, partial } = pinned('dt2Tests(() => {});', DEVICES);
    expect([...pins]).toEqual(['dt2']);
    expect(partial).toBe(false);
  });

  it('describeOn over an identifier is partial', () => {
    expect(pinned('describeOn(dev.id, () => {});', DEVICES).partial).toBe(true);
  });
});
