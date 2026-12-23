// The Nx tasks of a launcher run are shared by the outermost runs alive (resources.mjs nxTaskShare, launcher-runs.mjs).
import { mkdtempSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { LAUNCHER_ENV, LauncherRuns } from '../launcher-runs.mjs';
import { DEVICE_RUNS_AT_ONCE, NX_TASK_FLOOR, nxTaskShare } from '../resources.mjs';

describe('nxTaskShare', () => {
  it('gives a lone run the whole budget', () => {
    expect(nxTaskShare(24, 1)).toBe(24);
    expect(nxTaskShare(24, 0)).toBe(24);
  });
  it('divides the budget by the runs alive', () => {
    expect(nxTaskShare(24, 2)).toBe(12);
    expect(nxTaskShare(24, 3)).toBe(8);
  });
  it('keeps the floor with ten runs: four waiting device tasks leave room for the rest', () => {
    expect(NX_TASK_FLOOR).toBe(2 * DEVICE_RUNS_AT_ONCE);
    expect(nxTaskShare(24, 10)).toBe(NX_TASK_FLOOR);
  });
  it('never exceeds the budget of a small machine', () => {
    expect(nxTaskShare(4, 1)).toBe(4);
    expect(nxTaskShare(4, 5)).toBe(4);
  });
});

describe('LauncherRuns', () => {
  let dir;
  const live = new Set();
  const alive = (pid) => live.has(pid);
  beforeEach(() => {
    dir = mkdtempSync(join(tmpdir(), 'nx-runs-'));
    live.clear();
  });
  afterEach(() => rmSync(dir, { recursive: true, force: true }));

  it('counts a registered run until it releases', () => {
    const runs = new LauncherRuns(join(dir, 'runs'), alive);
    expect(runs.count()).toBe(0);
    live.add(10).add(11);
    const release = runs.register(10);
    runs.register(11);
    expect(runs.count()).toBe(2);
    release();
    release();
    expect(runs.count()).toBe(1);
  });
  it('ignores and removes a run whose process died', () => {
    const runs = new LauncherRuns(join(dir, 'runs'), alive);
    live.add(10);
    runs.register(10);
    runs.register(99);
    writeFileSync(join(dir, 'runs', 'note.txt'), 'x');
    expect(runs.count()).toBe(1);
    expect(readdirSync(join(dir, 'runs')).toSorted()).toEqual(['10.json', 'note.txt']);
  });
  it('is nested only under a launcher that lives', () => {
    const runs = new LauncherRuns(join(dir, 'runs'), alive);
    live.add(10);
    expect(runs.nested({})).toBe(false);
    expect(runs.nested({ [LAUNCHER_ENV]: '10' })).toBe(true);
    expect(runs.nested({ [LAUNCHER_ENV]: '99' })).toBe(false);
    expect(runs.nested({ [LAUNCHER_ENV]: 'x' })).toBe(false);
  });
  it('feeds the share: ten runs alive give the floor, one dead run does not count', () => {
    const runs = new LauncherRuns(join(dir, 'runs'), alive);
    for (let pid = 1; pid <= 10; pid++) {
      live.add(pid);
      runs.register(pid);
    }
    runs.register(500);
    expect(nxTaskShare(24, runs.count())).toBe(NX_TASK_FLOOR);
    expect(runs.count()).toBe(10);
  });
  it('joins: counts this run with the others and releases', () => {
    const runs = new LauncherRuns(join(dir, 'runs'), alive);
    live.add(1).add(2);
    runs.register(1);
    const joined = runs.join(2);
    expect(joined.runs).toBe(2);
    joined.release();
    expect(runs.count()).toBe(1);
  });
  it('counts this run alone when the sidecar cannot be written, and never throws', () => {
    writeFileSync(join(dir, 'blocked'), 'a file where the folder should be');
    const runs = new LauncherRuns(join(dir, 'blocked', 'runs'), alive);
    const joined = runs.join(2);
    expect(joined.runs).toBe(1);
    expect(() => joined.release()).not.toThrow();
    expect(nxTaskShare(24, joined.runs)).toBe(24);
  });
  it('counts this run alone when the folder cannot be read', () => {
    const runs = new LauncherRuns(join(dir, 'runs'), alive);
    const joined = runs.join(2);
    rmSync(join(dir, 'runs'), { recursive: true });
    expect(runs.count()).toBe(0);
    expect(() => joined.release()).not.toThrow();
  });
});
