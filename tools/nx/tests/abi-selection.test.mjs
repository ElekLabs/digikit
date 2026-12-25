// The decision of the runtime-abi class: which tests an area and a service edit select (docs/TESTING.md "The runtime-abi class").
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

describe('an area with dependents', () => {
  const areas = {
    scope: ['runtime/**'],
    exclude: [],
    testSources: [],
    hostProven: [],
    areas: {
      svc: {
        globs: ['runtime/svc/**'],
        tests: ['own:*'],
        dependents: ['user:*'],
      },
    },
  };
  const projects = [proj('own', 'a'), proj('user', 'b')];
  const run = (file, abi) =>
    areaSelection(projects, [file], areas, abi)
      .tests.map((t) => t.project)
      .toSorted();

  it('runs its tests only for none and additive, and everything for breaking', () => {
    expect(run('runtime/svc/x.rs', () => ({ runtime: 'none' }))).toEqual(['own']);
    expect(run('runtime/svc/x.rs', () => ({ runtime: 'additive' }))).toEqual(['own']);
    expect(run('runtime/svc/x.rs', () => ({ runtime: 'breaking' }))).toEqual(['own', 'user']);
  });

  it('fails closed to the wide selection when the class cannot be read', () => {
    expect(run('runtime/svc/x.rs', () => ({ error: 'boom' }))).toEqual(['own', 'user']);
    expect(run('runtime/svc/x.rs', undefined)).toEqual(['own', 'user']);
  });

  it('treats a classifier error as breaking: the conformance cells join and the note says why', () => {
    const got = areaSelection(projects, ['runtime/svc/x.rs'], areas, () => ({ error: 'boom' }));
    expect(got.breaking).toBe(true);
    expect(got.notes.some((n) => n.includes('runtime-abi failed (boom): treated as breaking'))).toBe(true);
  });

  it('reports a breaking class so the conformance cells join', () => {
    expect(areaSelection(projects, ['runtime/svc/x.rs'], areas, () => ({ runtime: 'breaking' })).breaking).toBe(true);
    expect(areaSelection(projects, ['runtime/svc/x.rs'], areas, () => ({ runtime: 'none' })).breaking).toBe(false);
  });
});

describe('an area with `conformanceOnBreaking`', () => {
  const areas = {
    scope: ['runtime/**'],
    exclude: [],
    testSources: [],
    hostProven: [],
    areas: { svc: { globs: ['runtime/svc/**'], tests: ['own:*'], conformanceOnBreaking: true } },
  };
  const projects = [proj('own', 'a')];
  const run = (abi) => areaSelection(projects, ['runtime/svc/x.rs'], areas, abi);

  it('runs its tests whatever the class and asks for the conformance cells when the class is breaking or unreadable', () => {
    for (const [abi, breaking] of [
      [() => ({ runtime: 'additive' }), false],
      [() => ({ runtime: 'breaking' }), true],
      [() => ({ error: 'boom' }), true],
    ]) {
      expect(run(abi).tests.map((t) => t.project)).toEqual(['own']);
      expect(run(abi).breaking).toBe(breaking);
    }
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
