// The nextest thread count follows the run size (tools/nx/resources.mjs nextestThreads, tools/nx/nx.mjs runSize).
import { describe, expect, it } from 'vitest';
import { gateEnv, runSize } from '../nx.mjs';
import { nextestThreads } from '../resources.mjs';

describe('runSize', () => {
  it('counts a single target run as one task', () => {
    expect(runSize(['run', 'patchkit:rust-tests-integration'])).toBe(1);
    expect(runSize(['run', 'patchkit:rust-tests', '--skip-nx-cache'])).toBe(1);
    expect(runSize(['patchkit:rust-tests'])).toBe(1);
  });
  it('multiplies explicit projects and targets in run-many', () => {
    expect(runSize(['run-many', '-t', 'rust-tests', '-p', 'a,b'])).toBe(2);
    expect(runSize(['run-many', '--targets=x,y', '--projects=a,b,c'])).toBe(6);
  });
  it('cannot tell for affected, all projects, patterns and exclusions', () => {
    expect(runSize(['affected', '-t', 'rust-tests'])).toBe(Infinity);
    expect(runSize(['run-many', '-t', 'rust-tests'])).toBe(Infinity);
    expect(runSize(['run-many', '-t', 'rust-tests', '-p', 'a,tag:x'])).toBe(Infinity);
    expect(runSize(['run-many', '-t', 'rust-tests', '-p', 'a*'])).toBe(Infinity);
    expect(runSize(['run-many', '-t', 'rust-tests', '-p', 'a', '--exclude', 'b'])).toBe(Infinity);
  });
});

describe('nextestThreads with idle cores', () => {
  it('caps a narrow run by the idle cores minus the reserve, with a floor of two', () => {
    expect(nextestThreads(12, 1, undefined, { idle: 11.6, keep: 4 })).toBe(7);
    expect(nextestThreads(12, 1, undefined, { idle: 20, keep: 4 })).toBe(12);
    expect(nextestThreads(12, 1, undefined, { idle: 3, keep: 4 })).toBe(2);
    expect(nextestThreads(12, 2, undefined, { idle: 6, keep: 0 })).toBe(6);
    expect(nextestThreads(12, 2, undefined, { idle: 5.9, keep: 0 })).toBe(5);
  });
  it('lets the override win and leaves a wide run at two', () => {
    expect(nextestThreads(12, 1, '9', { idle: 0, keep: 4 })).toBe(9);
    expect(nextestThreads(12, 50, undefined, { idle: 30, keep: 0 })).toBe(2);
  });
});

describe('nextestThreads', () => {
  it('gives a narrow run its share of the budget', () => {
    expect(nextestThreads(12, 1)).toBe(12);
    expect(nextestThreads(12, 2)).toBe(6);
    expect(nextestThreads(12, 3)).toBe(4);
    expect(nextestThreads(2, 1)).toBe(2);
  });
  it('keeps 2 in a wide or unknown run', () => {
    expect(nextestThreads(12, 4)).toBe(2);
    expect(nextestThreads(12, Infinity)).toBe(2);
  });
  it('takes the override and rejects a bad one', () => {
    expect(nextestThreads(12, Infinity, '7')).toBe(7);
    expect(() => nextestThreads(12, 1, '0')).toThrow(/DIGI_NEXTEST_THREADS/);
    expect(() => nextestThreads(12, 1, 'x')).toThrow(/DIGI_NEXTEST_THREADS/);
  });
});

describe('gateEnv', () => {
  it('drops DIGI_KEPT_TEST exported in the shell, so a gate run never attaches to a kept daemon', () => {
    expect(gateEnv({ DIGI_KEPT_TEST: '1', PATH: '/bin' })).toEqual({ PATH: '/bin' });
  });
});
