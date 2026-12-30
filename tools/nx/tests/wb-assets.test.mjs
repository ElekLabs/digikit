// What the background asset build of `mise run wb` decides (tools/nx/wb-assets.mjs), over a fake process runner.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { startInPs } from '../../patchkit/process-claim.mjs';
import { buildAssets, claimBuild, GROUPS, planAssets, REFRESH_INPUTS } from '../wb-assets.mjs';

it('a zombie counts as dead', () => {
  expect(startInPs('Z    Thu Dec 25 10:00:00 2026\n')).toBeUndefined();
  expect(startInPs('S+   Thu Dec 25 10:00:00 2026\n')).toBe('Thu Dec 25 10:00:00 2026');
});

describe('buildAssets', () => {
  const build = async (options, seen = []) => {
    await buildAssets({
      run: async (g) => {
        seen.push(['run', g.name]);
        return g.name === 'compiler';
      },
      record: (group, state) => seen.push([group, state]),
      ...options,
    });
    return seen;
  };

  it('marks both groups first, and a failed app build does not stop the compiler', async () => {
    const seen = [];
    await build({ plan: (groups) => (seen.push(['plan']), groups) }, seen);
    expect(seen).toEqual([
      ['app', 'building'],
      ['compiler', 'building'],
      ['plan'],
      ['run', 'app'],
      ['app', 'failed'],
      ['run', 'compiler'],
      ['compiler', 'ready'],
    ]);
  });

  it('builds the app beside a download, and records a compiler with nothing to build as missing', async () => {
    let downloaded;
    const later = new Promise((r) => (downloaded = r));
    const seen = [];
    await build(
      {
        plan: () => [GROUPS[0], { name: 'compiler', later }],
        record: (group, state) => {
          seen.push([group, state]);
          if (state === 'failed') downloaded({ name: 'compiler', missing: true });
        },
      },
      seen,
    );
    expect(seen.slice(2)).toEqual([
      ['run', 'app'],
      ['app', 'failed'],
      ['compiler', 'missing'],
    ]);
  });
});

describe('planAssets', () => {
  const plan = async ({ foreground = false, needed = true, download = async () => false, old = false } = {}) => {
    const entries = planAssets(GROUPS, {
      foreground,
      sourceBuildNeeded: () => needed,
      download,
      usable: () => old,
    });
    return Promise.all(entries.map((e) => e.later ?? e));
  };
  const [app, compiler] = GROUPS;

  it('copies the compiler first when it needs no download, and builds it from source in the foreground only', async () => {
    const offline = () => expect.fail('nothing to download');
    expect(await plan({ needed: false, download: offline })).toEqual([compiler, app]);
    expect(await plan({ foreground: true, download: offline })).toEqual(GROUPS);
  });

  it('puts a compiler to download last', async () => {
    expect(await plan({ download: async () => true })).toEqual([app, compiler]);
  });

  it('keeps a whole older compiler and writes its inputs anew, else leaves the compiler unbuilt', async () => {
    const refused = async () => Promise.reject(new Error('refused'));
    expect(await plan({ download: refused, old: true })).toEqual([app, REFRESH_INPUTS]);
    expect(await plan({ download: refused })).toEqual([app, { name: 'compiler', missing: true }]);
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
