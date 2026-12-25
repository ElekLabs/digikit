import { describe, expect, it } from 'vitest';
import { namedDeviceRuns, refusal } from '../device-ready.mjs';

const NOW = 1_000_000;
const HOUR = 3600;
const ready = {
  onMain: () => false,
  dirty: () => false,
  head: () => 'abc',
  prs: () => [{ number: 7, headRefOid: 'abc' }],
  oldestMissingFromMain: () => NOW - 23 * HOUR,
  checksNotPassed: () => [],
};
const ask = (facts, count = 10, env = {}) => refusal(count, { ...ready, ...facts }, env, NOW);
const fails = () => {
  throw new Error('error connecting to api.github.com\nmore');
};

describe('refusal', () => {
  it('allows a ready branch', () => expect(ask({})).toBeUndefined());
  it('allows 9 device tests whatever the state, and refuses 10', () => {
    expect(ask({ dirty: () => true }, 9)).toBeUndefined();
    expect(ask({ dirty: () => true }, 10)).toContain('Refused: a run of many device tests, but tracked files');
  });
  it('refuses when no open PR has HEAD as its head', () =>
    expect(ask({ prs: () => [{ number: 7, headRefOid: 'old' }] })).toContain('no open PR'));
  it('refuses when a commit of main older than 24 hours is missing', () =>
    expect(ask({ oldestMissingFromMain: () => NOW - 25 * HOUR })).toContain('over 24 hours old'));
  it('refuses when a required check has not passed', () =>
    expect(ask({ checksNotPassed: () => ['test'] })).toContain("CI isn't green on this commit yet (test)"));
  it('refuses when GitHub cannot be reached', () =>
    expect(ask({ prs: fails })).toContain("GitHub can't be reached (error connecting to api.github.com)"));
  it('refuses uncommitted changes on a commit of origin/main too', () =>
    expect(ask({ onMain: () => true, dirty: () => true })).toContain('uncommitted'));
  it('allows with an exception reason, and on a commit of origin/main', () => {
    expect(ask({ dirty: () => true }, 47, { DIGI_DEVICE_RUN_OK: 'bisect' })).toBeUndefined();
    expect(ask({ onMain: () => true, prs: fails }, 47)).toBeUndefined();
    expect(ask({ dirty: () => true }, 47, { DIGI_DEVICE_RUN_OK: ' ' })).toBeDefined();
  });
});

describe('namedDeviceRuns', () => {
  it('counts named runs: one per file target, one per project for a device target', () => {
    expect(namedDeviceRuns(['test-device--a--dt2', 'test-device-full--b--dn2', 'lint'], ['p', 'q'])).toBe(2);
    expect(namedDeviceRuns(['test-device--dt2'], ['p', 'q'])).toBe(2);
    expect(namedDeviceRuns(['lint'], [])).toBe(0);
  });
  it('is many when the names cannot say', () => {
    for (const target of ['test-device', 'test-device--a', 'device', 'harness-device-check'])
      expect(namedDeviceRuns([target], ['p'])).toBe(Infinity);
    expect(namedDeviceRuns(['test-device--a--dt2'], [])).toBe(Infinity);
    expect(namedDeviceRuns(['test-device--a--dt2'], ['tag:x'])).toBe(Infinity);
  });
});
