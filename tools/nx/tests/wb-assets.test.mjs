// What the background asset build of `mise run wb` decides (tools/nx/wb-assets.mjs), over a fake process runner.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { buildAssets, claimBuild, GROUPS, planAssets, startInPs } from '../wb-assets.mjs';

it('a zombie counts as dead', () => {
  expect(startInPs('Z    Thu Dec 25 10:00:00 2026\n')).toBeUndefined();
  expect(startInPs('S+   Thu Dec 25 10:00:00 2026\n')).toBe('Thu Dec 25 10:00:00 2026');
});

describe('buildAssets', () => {
  it('marks both groups first, and a failed app build does not stop the compiler', async () => {
    const seen = [];
    await buildAssets({
      run: async (target) => {
        seen.push(['run', target]);
        return target.endsWith('compiler');
      },
      record: (group, state) => seen.push([group, state]),
    });
    expect(seen).toEqual([
      ['app', 'building'],
      ['compiler', 'building'],
      ['run', '@digi/desktop:wb-assets-app'],
      ['app', 'failed'],
      ['run', '@digi/desktop:wb-assets-compiler'],
      ['compiler', 'ready'],
    ]);
  });
});

describe('planAssets', () => {
  const plan = async (foreground, needed, download = async () => false) => {
    const { build, missing } = await planAssets(GROUPS, {
      foreground,
      sourceBuildNeeded: () => needed,
      download,
    });
    return { build: build.map((g) => g.name), missing: missing.map((g) => g.name) };
  };
  const without = { build: ['app'], missing: ['compiler'] };
  const copied = { build: ['compiler', 'app'], missing: [] };

  it('never builds the compiler from source in the background, and copies it first when it can', async () => {
    expect(await plan(false, true)).toEqual(without);
    expect(await plan(false, true, async () => true)).toEqual(copied);
    expect(await plan(false, false, () => expect.fail('nothing to download'))).toEqual(copied);
    expect(await plan(false, true, async () => Promise.reject(new Error('refused')))).toEqual(without);
    expect(await plan(true, true)).toEqual({ build: ['app', 'compiler'], missing: [] });
  });
});

describe('claimBuild', () => {
  const dirs = [];
  afterEach(() => dirs.splice(0).forEach((d) => fs.rmSync(d, { recursive: true, force: true })));

  it('refuses while the claiming process runs, not once its pid names another', () => {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'wb-assets-'));
    dirs.push(dir);
    const running = new Map([[1, 'then']]);
    const startOf = (pid) => running.get(pid);
    expect(claimBuild(dir, { pid: 1, started: 'then' }, startOf)).toBe(true);
    expect(claimBuild(dir, { pid: 2, started: 'now' }, startOf)).toBe(false);
    running.set(1, 'later');
    expect(claimBuild(dir, { pid: 2, started: 'now' }, startOf)).toBe(true);
  });

  it('counts the live build process of a killed builder as still building', () => {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'wb-assets-'));
    dirs.push(dir);
    const state = {
      state: 'building',
      pid: 1,
      started: 'then',
      child: { pid: 3, started: 'child' },
    };
    fs.writeFileSync(path.join(dir, 'wb-assets-app.json'), JSON.stringify(state));
    const running = new Map([[3, 'child']]);
    const startOf = (pid) => running.get(pid);
    expect(claimBuild(dir, { pid: 2, started: 'now' }, startOf)).toBe(false);
    running.delete(3);
    expect(claimBuild(dir, { pid: 2, started: 'now' }, startOf)).toBe(true);
  });
});
