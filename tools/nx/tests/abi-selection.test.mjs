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
        contractOnly: ['runtime/svc/table.rs'],
        tests: ['own:*'],
        dependents: ['user:*'],
      },
    },
  };
  const projects = [proj('own', 'a'), proj('user', 'b')];
  const run = (file, abi) =>
    areaSelection(projects, [file], areas, abi)
      .tests.map((t) => t.project)
      .sort();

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
    expect(got.notes.some((n) => /runtime-abi failed \(boom\): treated as breaking/.test(n))).toBe(true);
  });

  it('keeps the service ABI table on the contract path, even for a breaking class', () => {
    expect(run('runtime/svc/table.rs', () => ({ runtime: 'breaking' }))).toEqual(['own']);
  });

  it('reports a breaking class so the conformance cells join', () => {
    expect(areaSelection(projects, ['runtime/svc/x.rs'], areas, () => ({ runtime: 'breaking' })).breaking).toBe(true);
    expect(areaSelection(projects, ['runtime/svc/x.rs'], areas, () => ({ runtime: 'none' })).breaking).toBe(false);
  });
});

describe('an edit of a service', () => {
  const projects = [
    proj('svc-crate', 'services/m'),
    proj('own-suite', 'services/m/tests/contract', ['svc-crate']),
    proj('namer', 'tests/n', ['svc-crate']),
  ];
  // every project's run is reached through the pack the edit changes
  const roots = new Map(
    projects.map((p) => [`${p.name}:test-device--${DEVICES[0]}`, { direct: new Set(), built: new Set(['services/m/src/x.rs']) }]),
  );
  const run = (serviceClass) => ownershipSelection(projects, { changed: ['services/m/src/x.rs'], serviceClass, roots });

  it('selects its own projects for none and additive', () => {
    for (const cls of ['none', 'additive'])
      expect(
        run(() => cls)
          .tests.map((t) => t.project)
          .sort(),
      ).toEqual(['own-suite', 'svc-crate']);
  });

  it('adds the projects that name it for breaking, and for a class it cannot tell', () => {
    expect(
      run(() => 'breaking')
        .tests.map((t) => t.project)
        .sort(),
    ).toEqual(['namer', 'own-suite', 'svc-crate']);
    expect(run(() => 'breaking').breaking).toBe(true);
    expect(
      run(() => undefined)
        .tests.map((t) => t.project)
        .sort(),
    ).toEqual(['namer', 'own-suite', 'svc-crate']);
    expect(run(undefined).breaking).toBe(false);
  });
});
