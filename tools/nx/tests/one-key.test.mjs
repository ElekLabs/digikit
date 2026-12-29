// The one-key rule (docs/TESTING.md "What a device test's cache key contains"): every device test file takes the narrow key and
// no all-modules variant exists. The full tier runs `test-device` itself, never replays, and the basic device check never replays.
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { cellShorts } from '../device-files.mjs';
import { DEVICE_IMAGES, DEVICE_PROFILES, deviceTargets, imagesOf } from '../device-tests.mjs';
import { forDevice, PATCHKIT_IF_NO_IMAGES, BUILT_OUTPUTS } from '../device-test-keys.mjs';
import { fullTierFlags, TIERS } from '../gate.mjs';
import { invocations } from '../test-subset.mjs';

const base = resolve(fileURLToPath(import.meta.url), '../../../..');
const root = 'tests/regression/runtime';
const importInputs = () => [];

describe('uncached runs', () => {
  it('runs the full tier with DIGIKIT_TIER=full and no cache replay', () => {
    expect(fullTierFlags(TIERS.full)).toEqual({ flags: ['--skip-nx-cache'], env: { DIGIKIT_TIER: 'full' } });
    expect(fullTierFlags(TIERS.merge)).toEqual({ flags: [], env: {} });
    expect(TIERS.full.targets).toContain('test-device');
    expect(TIERS.full.targets).not.toContain('test-device-all');
  });

  it('runs the basic device check in the same cached call as the other selected tasks', () => {
    const projects = [
      { name: 'p', targets: ['test-device--x--dn2'] },
      { name: 'gate-device-check-basic', targets: ['device'] },
    ];
    const pairs = [
      { project: 'p', target: 'test-device--x--dn2' },
      { project: 'gate-device-check-basic', target: 'device' },
    ];
    expect(
      invocations(pairs, projects)
        .flat()
        .filter((arg) => arg.startsWith('--')),
    ).toEqual([]);
  });
});

describe('patchkit key of a device without prebuilt images', () => {
  const holdsKey = (inputs, device) =>
    forDevice(inputs, device).some((i) => i?.dependentTasksOutputFiles === `dist/bytes/patchkit-test-${device}.key`);
  it('is added for a device without an acceptance cell and not for one with it', () => {
    const inputs = [PATCHKIT_IF_NO_IMAGES];
    // `nocell`: a short id with no device file, so no acceptance cell
    expect(holdsKey(inputs, 'nocell')).toBe(true);
    for (const cell of cellShorts()) expect(holdsKey(inputs, cell)).toBe(false);
  });

  it('is left out of the device runs of every device with prebuilt images', () => {
    const t = deviceTargets(
      'test-device',
      root,
      ['a.device.test.ts'],
      [{ files: ['a.device.test.ts'], devices: ['dn2', 'st'] }],
      null,
      importInputs,
      () => [],
      false,
      {
        base,
        own: [],
        services: new Set(),
        modulesUnderTest: [],
        moduleUnderTestRoots: {},
        projectDevices: ['dn2', 'st'],
      },
    );
    const has = (deviceRun, device) =>
      t[deviceRun].inputs.some((i) => i?.dependentTasksOutputFiles === `dist/bytes/patchkit-test-${device}.key`);
    expect(has('test-device--st', 'st')).toBe(false);
    expect(has('test-device--dn2', 'dn2')).toBe(false);
  });
});

describe('image digests of a device run', () => {
  // the task that writes the digest a pattern names: `images.sha256` the merge, `images-<device>…` the images of that device (the merge holds them too)
  const producers = (pattern) => {
    if (/^dist\/bytes\/images-\*-profile\.sha256$/.test(pattern)) return [DEVICE_PROFILES];
    const device = /^dist\/bytes\/images-([a-z0-9*]+)/.exec(pattern)?.[1];
    if (device === '*') return [...cellShorts().map(imagesOf), DEVICE_IMAGES];
    return device ? [imagesOf(device), DEVICE_IMAGES] : [DEVICE_IMAGES];
  };
  const make = (narrow) =>
    deviceTargets(
      'test-device',
      root,
      ['a.device.test.ts'],
      [{ files: ['a.device.test.ts'], devices: ['dn2', 'dt2'] }],
      null,
      importInputs,
      () => [],
      false,
      {
        base,
        own: [],
        narrow,
        services: new Set(),
        modulesUnderTest: [],
        moduleUnderTestRoots: {},
        projectDevices: ['dn2', 'dt2'],
      },
    );
  for (const narrow of [true, false])
    it(`every image digest in a ${narrow ? 'narrow' : 'full'} key is written by a task the run depends on`, () => {
      const targets = make(narrow);
      let digests = 0;
      // the tasks a target depends on, through the device runs a no-op parent stands for (the key reads transitive outputs)
      const closure = (name, seen = new Set()) => {
        for (const dep of targets[name]?.dependsOn ?? []) if (!seen.has(dep)) closure(dep, seen.add(dep));
        return seen;
      };
      for (const [name, target] of Object.entries(targets)) {
        for (const input of target.inputs ?? []) {
          const pattern = input?.dependentTasksOutputFiles;
          if (typeof pattern !== 'string' || !pattern.startsWith('dist/bytes/images')) continue;
          digests++;
          expect(
            producers(pattern).some((task) => closure(name).has(task)),
            `${name}: ${pattern}`,
          ).toBe(true);
        }
      }
      expect(digests).toBeGreaterThan(0);
    });

  it('a full key of a device run holds the digest of its own image', () => {
    const own = cellShorts()[0];
    const inputs = forDevice(BUILT_OUTPUTS, own).map((i) => i?.dependentTasksOutputFiles);
    expect(inputs).toContain(`dist/bytes/images-${own}.sha256`);
    expect(inputs).not.toContain('dist/bytes/images.sha256');
  });
});
