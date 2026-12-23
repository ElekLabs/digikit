import { describe, expect, it } from 'vitest';
import { deviceNeeds, parseNeeds, selectingPart } from '../src/device-needs.ts';

const docs = [
  { device: { short: 'dt2' }, capabilities: { dsp: 'sharc' } },
  { device: { short: 'dn2' }, capabilities: { dsp: 'sharc' } },
  { device: { short: 'st' }, capabilities: { dsp: 'none' } },
];

describe('parseNeeds', () => {
  it('takes the smallest block and leaves defaults to the resolver', () => {
    expect(parseNeeds({}, 'a.ts')).toEqual({});
    expect(parseNeeds({ firmware: 'boot order' }, 'a.ts')).toEqual({ firmware: 'boot order' });
  });

  it.each([
    [{ firmware: '  ' }, /deviceNeeds\.firmware/],
    [{ firmware: 'x', extra: 1 }, /deviceNeeds\.extra is an unknown field/],
    [{ firmware: 'x', dsp: 'full' }, /deviceNeeds\.dsp/],
    [{ firmware: 'x', modules: [] }, /deviceNeeds\.modules must not be empty/],
    [{ firmware: 'x', sources: 'a' }, /deviceNeeds\.sources must be a list/],
    [{ firmware: 'x', patchSets: ['a', 'a'] }, /deviceNeeds\.patchSets must not repeat/],
    [{ firmware: 'x', aliases: { a: 1 } }, /deviceNeeds\.aliases/],
    [{ firmware: 'x', aliases: {} }, /deviceNeeds\.aliases must not be empty/],
    [{ firmware: 'x', compiles: false }, /deviceNeeds\.compiles/],
    [{ firmware: 'x', everyDevice: 'yes' }, /deviceNeeds\.everyDevice/],
    [{ firmware: 'x', plusdrive: false }, /deviceNeeds\.plusdrive/],
    [{ firmware: 'x', incidental: [{ module: 'a' }] }, /deviceNeeds\.incidental/],
    [{ firmware: 'x', incidental: [] }, /deviceNeeds\.incidental/],
    [{ firmware: 'x', devices: [] }, /deviceNeeds\.devices must not be empty/],
    [{ firmware: 'x', devices: ['dt9'] }, /deviceNeeds\.devices must name only/],
    [{ firmware: 'x', devices: { where: 'a' } }, /deviceNeeds\.devices selector/],
    [{ firmware: 'x', devices: { where: 'a', is: 'b', contains: 'c' } }, /deviceNeeds\.devices selector/],
    ['text', /argument/],
  ])('refuses %j', (raw, message) => {
    expect(() => parseNeeds(raw, 'a.ts')).toThrow(message);
  });
});

describe('deviceNeeds devices', () => {
  const env = {};
  it('defaults to dt2 and dn2', () => {
    expect(deviceNeeds({ firmware: 'x' }, { env }).resolvedDevices).toEqual(['dt2', 'dn2']);
  });
  it('takes a list as given', () => {
    expect(deviceNeeds({ firmware: 'x', devices: ['st'] }, { env }).resolvedDevices).toEqual(['st']);
  });
  it("takes every known device for 'all'", () => {
    expect(deviceNeeds({ firmware: 'x', devices: 'all' }, { env }).resolvedDevices).toEqual(['dt2', 'dn2', 'st']);
  });
  it('resolves a selector over the device files', () => {
    const needs = deviceNeeds({ firmware: 'x', devices: { where: 'capabilities.dsp', is: 'sharc' } }, { env, docs });
    expect(needs.resolvedDevices).toEqual(['dt2', 'dn2']);
  });
  it('reads the repository device files for a selector when it gets no documents', () => {
    expect(() => deviceNeeds({ firmware: 'x', devices: { where: 'no.such.path', is: 'b' } }, { env })).toThrow(
      /no devices\/\*\.toml has/,
    );
  });
  it('narrows to DIGI_DEVICE, also to nothing', () => {
    expect(deviceNeeds({ firmware: 'x' }, { env: { DIGI_DEVICE: 'dn2' } }).resolvedDevices).toEqual(['dn2']);
    expect(deviceNeeds({ firmware: 'x', devices: ['dt2'] }, { env: { DIGI_DEVICE: 'dn2' } }).resolvedDevices).toEqual(
      [],
    );
  });
  it('refuses an unknown DIGI_DEVICE', () => {
    expect(() => deviceNeeds({ firmware: 'x' }, { env: { DIGI_DEVICE: 'zz' } })).toThrow(/DIGI_DEVICE/);
  });
  it('freezes the result', () => {
    const needs = deviceNeeds({ firmware: 'x', modules: ['a'] }, { env });
    expect(Object.isFrozen(needs)).toBe(true);
    expect(Object.isFrozen(needs.modules)).toBe(true);
    expect(Object.isFrozen(needs.resolvedDevices)).toBe(true);
  });
});

describe('variants', () => {
  const pool = [
    { device: { short: 'dt2' }, capabilities: { sample_pool: 'stock' } },
    { device: { short: 'dn2' }, capabilities: { sample_pool: 'ddr' } },
    { device: { short: 'st' }, capabilities: { sample_pool: 'none' } },
  ];
  const ddr = { where: 'capabilities.sample_pool', is: 'ddr' };
  const stock = { where: 'capabilities.sample_pool', is: 'stock' };
  const spec = { modules: ['a'], variants: [{ devices: ddr }, { devices: stock, modules: ['b'] }] };
  it('folds each variant into the shared needs and runs on the union of their devices', () => {
    const needs = deviceNeeds(spec, { docs: pool, env: {} });
    expect(needs.resolvedDevices).toEqual(['dt2', 'dn2']);
    expect(needs.needsFor('dn2')).toEqual({ modules: ['a'], devices: ddr });
    expect(needs.needsFor('dt2')).toEqual({ modules: ['a', 'b'], devices: stock });
    expect(needs.needsFor('st')).toBeUndefined();
  });
  it('refuses variants that overlap on a device', () => {
    const overlap = { variants: [{ devices: ['dt2', 'dn2'] }, { devices: ddr }] };
    expect(() => parseNeeds(overlap, 'a.ts', pool)).toThrow(/variants\[1\] overlaps variants\[0\] on dn2/);
  });
  it('refuses a device of `devices` that no variant covers, and a variant outside `devices`', () => {
    expect(() => parseNeeds({ devices: ['dt2', 'dn2'], variants: [{ devices: ddr }] }, 'a.ts', pool)).toThrow(
      /leave dt2 without needs/,
    );
    expect(() =>
      parseNeeds({ devices: ['dn2'], variants: [{ devices: ddr }, { devices: stock }] }, 'a.ts', pool),
    ).toThrow(/name dt2, which `devices` leaves out/);
  });
  it('accepts variants that cover `devices` exactly', () => {
    expect(() =>
      parseNeeds({ devices: ['dt2', 'dn2'], variants: [{ devices: ddr }, { devices: stock }] }, 'a.ts', pool),
    ).not.toThrow();
  });
  it('refuses a malformed variant', () => {
    expect(() => parseNeeds({ variants: [] }, 'a.ts', pool)).toThrow(/variants must be a non-empty list/);
    expect(() => parseNeeds({ variants: [{ modules: ['a'] }] }, 'a.ts', pool)).toThrow(/devices is required/);
    expect(() => parseNeeds({ variants: [{ devices: ddr, firmware: 'x' }] }, 'a.ts', pool)).toThrow(/firmware/);
    expect(() => parseNeeds({ variants: [{ devices: ddr, variants: [] }] }, 'a.ts', pool)).toThrow(/cannot nest/);
  });
  it('leaves the descriptive fields out of the selecting part', () => {
    expect(
      selectingPart({
        firmware: 'x',
        modules: ['a'],
        incidental: [{ module: 'a', reason: 'r' }],
        variants: [{ devices: ['dt2'], incidental: [{ module: 'a', reason: 'q' }] }],
      }),
    ).toEqual({ modules: ['a'], variants: [{ devices: ['dt2'] }] });
  });
});
