// device-literals: allow
// The primary-device policy of the merge gate (docs/TESTING.md "Primary device"): which device runs of a selected device test stay.
import { describe, expect, it } from 'vitest';
import { ownershipSelection } from '../device-owners.mjs';
import { gateContext } from '../gate-context.mjs';
import { fileDevices, recordDevices } from '../device-tests.mjs';
import { breakingConformance, narrowToPrimary, primaryDevice, sliceOfBase, sliceOfFile } from '../primary-device.mjs';

const test = (file, devs, extra = {}) => ({
  project: 'p',
  file,
  targets: devs.map((d) => `test-device--${file}--${d}`),
  ...extra,
});
const deviceRuns = (tests) => tests.map((t) => t.targets.map((x) => x.split('--').at(-1)));
const primary = primaryDevice();

describe('primary device', () => {
  it('is read from config/gate.json', () => {
    expect(primary).toBe('dn2');
  });

  it('keeps only the primary device run of a test that lists several devices', () => {
    expect(deviceRuns(narrowToPrimary([test('a', ['dt2', 'dn2'])], { primary }))).toEqual([['dn2']]);
  });

  it('keeps the device runs of a test that does not list the primary device', () => {
    const got = narrowToPrimary([test('a', ['dt2']), test('b', ['st'])], { primary });
    expect(deviceRuns(got)).toEqual([['dt2'], ['st']]);
  });

  it('adds the device runs of a device whose inputs changed', () => {
    const got = narrowToPrimary([test('a', ['dt2', 'dn2'])], { primary, extra: ['dt2'] });
    expect(deviceRuns(got)).toEqual([['dt2', 'dn2']]);
  });

  it('keeps every device run of an everyDevice record', () => {
    const got = narrowToPrimary([test('a', ['dt2', 'dn2'], { everyDevice: true })], { primary });
    expect(deviceRuns(got)).toEqual([['dt2', 'dn2']]);
  });

  it('keeps every device run with allDevices', () => {
    const got = narrowToPrimary([test('a', ['dt2', 'dn2'])], { primary, allDevices: true });
    expect(deviceRuns(got)).toEqual([['dt2', 'dn2']]);
  });
});

describe('rotation', () => {
  const N = 4;
  const files = Array.from({ length: 40 }, (_, i) => `tests/f${i}.device.test.ts`);
  const all = files.map((f) => test(f, ['dt2', 'dn2']));
  const bases = Array.from({ length: 40 }, (_, i) => `${(i * 2654435761).toString(16).padStart(8, '0')}abcdef`);
  const run = (slice) => narrowToPrimary(all, { primary, rotation: { n: N, slice } });
  const added = (got) => got.flatMap((t) => t.rotated ?? []);

  it('picks the same slice for the same base and covers every slice over different bases', () => {
    expect(sliceOfBase(bases[3], N)).toBe(sliceOfBase(bases[3], N));
    expect(new Set(bases.map((b) => sliceOfBase(b, N)))).toEqual(new Set([0, 1, 2, 3]));
  });

  it('takes the slice from DIGI_ROTATION_SEED when set', () => {
    const seed = { DIGI_ROTATION_SEED: bases[5] };
    expect(sliceOfBase(bases[9], N, seed)).toBe(sliceOfBase(bases[5], N, {}));
  });

  it('puts a file in exactly one slice, so the slices partition the files', () => {
    const per = [0, 1, 2, 3].map((k) =>
      run(k)
        .filter((t) => t.rotated)
        .map((t) => t.file),
    );
    expect(per.flat().sort()).toEqual([...files].sort());
  });

  it('adds the non-primary device runs of the slice only', () => {
    const got = run(1);
    for (const t of got) {
      const inSlice = sliceOfFile(t, N) === 1;
      expect(deviceRuns([t])[0]).toEqual(inSlice ? ['dt2', 'dn2'] : ['dn2']);
    }
    expect(added(got).every((x) => x.endsWith('--dt2'))).toBe(true);
  });

  it('adds nothing with rotation 0 or 1 and leaves allDevices unchanged', () => {
    for (const n of [0, 1]) {
      expect(deviceRuns(narrowToPrimary(all, { primary, rotation: { n, slice: 0 } }))).toEqual(
        deviceRuns(narrowToPrimary(all, { primary })),
      );
    }
    expect(narrowToPrimary(all, { primary, allDevices: true, rotation: { n: N, slice: 0 } })).toEqual(all);
  });

  it('never adds a device the test does not list', () => {
    const only = files.map((f) => test(f, ['dn2']));
    for (let k = 0; k < N; k++)
      expect(deviceRuns(narrowToPrimary(only, { primary, rotation: { n: N, slice: k } }))).toEqual(deviceRuns(only));
  });
});

describe('device inputs that bring other device runs back', () => {
  const projects = [
    {
      name: 'core/input',
      root: 'core/input',
      targets: ['test-device--a--dt2', 'test-device--a--dn2'],
      metadata: { runtimeAcceptance: [{ files: ['tests/a.device.test.ts'], everyDevice: true }] },
    },
  ];
  it('carries everyDevice from the record to the selected test', () => {
    const roots = new Map([['core/input:test-device--a--dt2', { direct: new Set(), built: new Set(['core/input/src/x.rs']) }]]);
    const got = ownershipSelection(projects, { changed: ['core/input/src/x.rs'], roots });
    expect(got.tests.map((t) => t.everyDevice)).toEqual([true]);
  });

  it('names the device of a changed generated port entry and of a declaration entry with devices', () => {
    const ctx = gateContext('/x', 'main', {
      read: (f) =>
        f.startsWith('ports/fw') ? '[[hook]]\nname = "h"\ndevices = ["dt2"]\nusers = ["core/input"]\n' : '',
      show: () => undefined,
      deviceGlobs: () => [{ short: 'dt2', globs: ['ports/dt2-*.toml'] }],
    });
    expect(ctx.portDevices('ports/fw/input.toml')).toEqual(['dt2']);
    const got = ownershipSelection(projects, {
      changed: ['ports/fw/input.toml', 'ports/dt2-1.0.toml'],
      portUsers: () => ['core/input'],
      portDevices: ctx.portDevices,
      portEntries: (f) => (f.startsWith('ports/dt2') ? { users: [], wide: false } : undefined),
      deviceOf: (f) => (f.startsWith('ports/dt2') ? 'dt2' : undefined),
    });
    expect(got.deviceRunDevices).toEqual(['dt2']);
    expect(got.devices).toEqual([]);
  });
});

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

  it('gives a selected record the device runs of the devices that match, and the policy narrows them to the primary device', () => {
    const recs = [{ files: ['a'], devices: selector }];
    const devs = fileDevices('a', recs);
    expect(devs).toEqual(['dt2', 'dn2', 'st']);
    const got = narrowToPrimary([test('a', devs)], { primary });
    expect(deviceRuns(got)).toEqual([[primary]]);
  });
});

describe('breaking-path conformance cells', () => {
  const ids = ['a:test-conformance', 'b:test-conformance'];
  it('run on the primary device only, except the cell the change owns', () => {
    expect(breakingConformance(ids, ['a:test-conformance'], { primary })).toEqual([
      'a:test-conformance',
      `b:test-conformance--${primary}`,
    ]);
  });
  it('keep both devices with --all-devices or a changed device-specific input', () => {
    expect(breakingConformance(ids, [], { primary, allDevices: true })).toEqual(ids);
    expect(breakingConformance(ids, [], { primary, extra: ['dt2'] })).toEqual(ids);
  });
});
