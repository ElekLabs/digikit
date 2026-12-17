// The nextest thread count follows the run size (tools/nx/resources.mjs nextestThreads, tools/nx/nx.mjs runSize).
import { describe, expect, it } from 'vitest';
import { affectedQuery, gateEnv, nothingAffected, runSize } from '../nx.mjs';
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

describe('nothingAffected', () => {
  const answer = (text) => () => text;
  const args = ['affected', '--base', 'origin/main', '-t', 'test-device,test-e2e', '--exclude=x'];
  it('asks Nx for the projects that have the run targets, with the run selection', () => {
    let query;
    nothingAffected(args, (q) => ((query = q), '[]'));
    expect(query).toEqual([
      'show',
      'projects',
      '--affected',
      '--json',
      '--withTarget=test-device,test-e2e',
      '--base=origin/main',
      '--exclude=x',
    ]);
  });
  const query = (...rest) => affectedQuery(['affected', ...rest]);
  const WITH = ['show', 'projects', '--affected', '--json'];
  it('knows every form of its list and nothing else', () => {
    expect(query('-t', 'a', '--files', 'x.ts', 'y/z.rs')).toEqual([
      ...WITH,
      '--withTarget=a',
      '--files',
      'x.ts',
      'y/z.rs',
    ]);
    expect(query('--files=x.ts', '--target=a', '--head', 'h', '-p', 'p1,p2', '--uncommitted', '--untracked')).toEqual([
      ...WITH,
      '--withTarget=a',
      '--files',
      'x.ts',
      '--head=h',
      '--projects=p1,p2',
      '--uncommitted',
      '--untracked',
    ]);
    expect(
      query('--targets', 'a', '--targets=b', '--skip-nx-cache', '--output-style=static', '--exclude', '!tag:x'),
    ).toEqual([...WITH, '--withTarget=a,b', '--exclude=!tag:x']);
    expect(query('-t', 'a', '--output-style', 'stream')).toEqual([...WITH, '--withTarget=a']);
  });
  it('has no answer for any doubt, so the slot is taken', () => {
    for (const doubt of [
      [], // no target
      ['--base', 'main'], // no target
      ['-t', 'a', '--parallel=3'], // unknown flag
      ['-t', 'a', 'stray'], // stray value
      ['-t', 'a', '--', 'x'], // `--` ends the flags
      ['-t', 'a', '--base'], // flag without its value
      ['-t', 'a', '--base', '--head', 'h'], // value is another flag
      ['-t', 'a', '--files'], // no files
      ['-t', 'a', 'constructor'], // an object key is no flag
      ['-t'],
    ])
      expect(query(...doubt)).toBeUndefined();
    expect(affectedQuery(['run-many', '-t', 'a'])).toBeUndefined();
  });
  it('is true only for an empty answer', () => {
    expect(nothingAffected(args, answer('Creating project graph\n[]\n'))).toBe(true);
    expect(nothingAffected(args, answer('["a"]'))).toBe(false);
  });
  it('keeps the slot when the query fails or the run is not an affected run', () => {
    expect(
      nothingAffected(args, () => {
        throw new Error('x');
      }),
    ).toBe(false);
    expect(nothingAffected(args, answer('garbage'))).toBe(false);
    expect(nothingAffected(['run-many', '-t', 'a'], answer('[]'))).toBe(false);
    expect(nothingAffected(['affected', '-t', 'a', '--files', 'x', '--bogus'], answer('[]'))).toBe(false);
  });
});
