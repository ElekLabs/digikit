import { describe, expect, it } from 'vitest';
import { isHeavyRun } from '../bench-lock.mjs';

describe('isHeavyRun', () => {
  it.each([
    ['a device-only run', ['test-device--x']],
    ['a -full device run', ['test-device-full']],
    ['an -all-modules run', ['test-conformance-all-modules']],
    ['the e2e level', ['e2e']],
    ['the integration level', ['integration']],
    ['a tier run with a device target', ['lint', 'objects-check', 'test-device--x']],
    ['an integration test suite', ['test-host-integration', 'python-tests-integration', 'test-assembly']],
    ['rust-tests of a crate that is not hermetic', ['rust-tests']],
  ])('%s is heavy', (_name, targets) => {
    expect(isHeavyRun(targets)).toBe(true);
  });

  it.each([
    'device',
    'harness-device-check',
    'fx-track-ui-device-check',
    'fx-pages-ui-device-check',
    'project-menus-device-check',
    'transfer-cli-device-check',
  ])('gate-device-check-basic:%s is heavy', (target) => {
    expect(isHeavyRun([target], [], ['gate-device-check-basic'])).toBe(true);
  });

  it.each(['objects-check', 'catalog-check', 'repo-check'])('%s is light', (target) => {
    expect(isHeavyRun([target])).toBe(false);
  });

  it.each([
    ['rust-tests of hermetic crates', ['rust-tests'], ['rust-cached']],
    [
      'a tier run of unit, static and check targets',
      ['lint', 'test-host', 'objects-check', 'catalog-check', 'repo-check'],
      [],
    ],
    ['the unit level', ['test'], []],
    ['a unit target', ['test-host'], []],
    ['a lint target', ['lint'], []],
    ['no known target', ['build'], []],
  ])('%s is light', (_name, targets, tags) => {
    expect(isHeavyRun(targets, tags)).toBe(false);
  });
});
