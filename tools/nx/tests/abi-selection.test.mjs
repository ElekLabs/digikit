// The decision of the runtime-abi class: what an area and a service edit add (docs/TESTING.md "The runtime-abi class").
import { describe, expect, it } from 'vitest';
import { DEVICES, ownershipSelection } from '../device-owners.mjs';
import { areaSelection } from '../runtime-areas.mjs';

const proj = (name, root, modulesUnderTest = []) => ({
  name,
  root,
  modulesUnderTest,
  targets: [`test-device--${DEVICES[0]}`],
  metadata: { runtimeAcceptance: [{ files: ['t.device.test.ts'], modules: [] }] },
});

describe('an area with conformanceOnBreaking', () => {
  const areas = {
    scope: ['runtime/**'],
    exclude: [],
    testSources: [],
    hostProven: [],
    areas: { svc: { globs: ['runtime/svc/**'], conformanceOnBreaking: true, tests: ['own:*'] } },
  };
  const got = (abi) => areaSelection([proj('own', 'a')], ['runtime/svc/x.rs'], areas, abi);

  it('asks for the conformance cells for a breaking class and for a classifier error, not else', () => {
    expect(got(() => ({ runtime: 'breaking' })).breaking).toBe(true);
    expect(got(() => ({ error: 'boom' })).breaking).toBe(true);
    expect(got(() => ({ runtime: 'none' })).breaking).toBe(false);
    expect(got(() => ({ runtime: 'additive' })).breaking).toBe(false);
    expect(got(undefined).breaking).toBe(false);
  });
});

describe('an area entry `project:*`', () => {
  it('includes the test projects in folders below the project', () => {
    const areas = {
      scope: [],
      exclude: [],
      testSources: [],
      hostProven: [],
      areas: { a: { globs: ['p/**'], tests: ['p:*'] } },
    };
    const projects = [proj('p', 'r/p'), proj('below', 'r/p/tests/x'), proj('beside', 'r/px')];
    const got = areaSelection(projects, ['p/x.c'], areas).tests.map((t) => t.project);
    expect(got.toSorted()).toEqual(['below', 'p']);
  });
});

describe('an edit of a service', () => {
  const projects = [
    proj('svc-crate', 'services/m'),
    proj('own-suite', 'services/m/tests/contract', ['svc-crate']),
    proj('namer', 'tests/n', ['svc-crate']),
  ];
  const run = (serviceClass) => ownershipSelection(projects, { changed: ['services/m/src/x.rs'], serviceClass });

  it('selects its own projects for none and additive', () => {
    for (const cls of ['none', 'additive'])
      expect(
        run(() => cls)
          .tests.map((t) => t.project)
          .toSorted(),
      ).toEqual(['own-suite', 'svc-crate']);
  });

  it('adds the projects that name it for breaking, and for a class it cannot tell', () => {
    expect(
      run(() => 'breaking')
        .tests.map((t) => t.project)
        .toSorted(),
    ).toEqual(['namer', 'own-suite', 'svc-crate']);
    expect(run(() => 'breaking').breaking).toBe(true);
    expect(
      run(() => undefined)
        .tests.map((t) => t.project)
        .toSorted(),
    ).toEqual(['namer', 'own-suite', 'svc-crate']);
    expect(run(undefined).breaking).toBe(false);
  });
});
