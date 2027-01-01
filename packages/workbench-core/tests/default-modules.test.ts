// Default modules (packages/workbench-core/src/firmware/default-modules-core.ts): the unticked choices and the install run over a fake device.
import assert from 'node:assert/strict';
import { test } from 'vitest';
import { supportsIn } from '../src/library/manifest.ts';
import { DkError } from '@digi/dk-session';
import {
  DefaultModuleError,
  installDefaults,
  parseUnticked,
  patchSetFor,
  tickedIds,
  withTick,
  type DefaultOps,
} from '../src/firmware/default-modules-core.ts';
import { buildLibrary, waitForRuntime } from '../src/firmware/default-modules-session.ts';

test('the build line counts the compiles that ended and names the oldest open one', async () => {
  const lines: string[] = [];
  await buildLibrary(
    async (_ids, emit) => {
      emit({ event: 'build', id: 'em/a' });
      emit({ event: 'build', id: 'em/b' });
      emit({ event: 'built', id: 'em/a', done: 1, total: 2 });
      emit({ event: 'built', id: 'em/b', done: 2, total: 2 });
      return { library: [], failed: [] };
    },
    ['em/a', 'em/b'],
    (text) => lines.push(text),
  );
  assert.deepEqual(lines, ['Compiling a', 'Compiling 1 of 2: a', 'Compiling 2 of 2: b']);
});

const entries = [
  { id: 'digikit/remote', summary: 'Remote control over USB' },
  { id: 'digikit/debug', summary: 'Debug' },
];

test('entries are ticked unless the user unticked them, per device', () => {
  assert.deepEqual(tickedIds(entries, {}, 'dt2'), ['digikit/remote', 'digikit/debug']);
  let u = withTick({}, 'dt2', 'digikit/debug', false);
  assert.deepEqual(tickedIds(entries, u, 'dt2'), ['digikit/remote']);
  assert.deepEqual(tickedIds(entries, u, 'dn2'), ['digikit/remote', 'digikit/debug']);
  u = withTick(u, 'dt2', 'digikit/debug', true);
  assert.deepEqual(tickedIds(entries, u, 'dt2'), ['digikit/remote', 'digikit/debug']);
});

test('the saved choice is read back, and garbage is no choice', () => {
  const u = withTick({}, 'dn2', 'digikit/remote', false);
  assert.deepEqual(parseUnticked(JSON.stringify(u)), u);
  for (const bad of [null, '', 'x', '[]', '{"dt2":"a"}', '{"dt2":[1]}']) assert.deepEqual(parseUnticked(bad), {});
});

class Fake implements DefaultOps {
  paths = new Map([
    ['digikit/remote', 'modules/remote.dkm'],
    ['digikit/debug', 'modules/debug.dkm'],
    ['em/other', 'modules/other.dkm'],
  ]);
  card = new Set<string>();
  /** Modules whose file on the card differs from the fresh build: `install` replaces it. */
  stale = new Set<string>();
  now: string[] = [];
  selected: string[][] = [];
  calls: string[] = [];
  failUpload: string | null = null;
  loadsAfterRestart = true;
  /** Library entries that are source only until `build` compiled them. */
  sourceOnly = new Set<string>();
  built = new Set<string>();
  failBuild: Record<string, string> = {};
  async build(ids: string[]) {
    this.calls.push('build');
    for (const id of ids) if (!this.failBuild[id]) this.built.add(id);
    return this.failBuild;
  }
  pathOf(id: string) {
    return this.sourceOnly.has(id) && !this.built.has(id) ? undefined : this.paths.get(id);
  }
  async waitForRuntime() {
    this.calls.push('wait');
  }
  async install(ids: string[], next: (id: string) => void) {
    const uploaded: string[] = [];
    for (const id of ids) {
      next(id);
      this.calls.push(`upload ${id}`);
      if (this.failUpload === id) throw new Error('E_NO_SPACE');
      const path = this.paths.get(id)!;
      if (this.card.has(path) && !this.stale.has(id)) continue;
      this.stale.delete(id);
      this.card.add(path);
      uploaded.push(id);
    }
    return uploaded;
  }
  async loaded() {
    return this.now;
  }
  /** Why the selection cannot be written, when it cannot. */
  blocked: string | undefined;
  async addToSelection(paths: string[]) {
    this.calls.push('select');
    if (this.blocked) return this.blocked;
    this.selected.push(paths);
    return undefined;
  }
  async restart() {
    this.calls.push('restart');
    if (this.loadsAfterRestart && !this.blocked)
      this.now = [
        ...new Set([...this.now, ...this.selected.at(-1)!.map((p) => [...this.paths].find(([, v]) => v === p)![0])]),
      ];
    return this.now;
  }
}

test('uploads each module, adds them to the selection, restarts once', async () => {
  const d = new Fake();
  d.now = ['em/other'];
  const seen: string[] = [];
  const lines = await installDefaults(d, ['digikit/remote', 'digikit/debug'], (p) =>
    seen.push(`${p.done}/${p.total} ${p.text}`),
  );
  assert.deepEqual(d.calls, ['build', 'wait', 'upload digikit/remote', 'upload digikit/debug', 'select', 'restart']);
  assert.deepEqual(d.selected, [['modules/remote.dkm', 'modules/debug.dkm']]);
  assert.deepEqual(lines, [
    'digikit/remote: uploaded',
    'digikit/debug: uploaded',
    'enabled digikit/remote, digikit/debug (restarted once)',
  ]);
  assert.match(seen[2]!, /^1\/4 Installing digikit\/remote \(1 of 2\)$/);
  assert.match(seen.at(-1)!, /^4\/4 /);
});

test('a module that is on the card and loaded costs no select and no restart', async () => {
  const d = new Fake();
  d.card.add('modules/remote.dkm');
  d.now = ['digikit/remote'];
  const lines = await installDefaults(d, ['digikit/remote']);
  assert.deepEqual(d.calls, ['build', 'wait', 'upload digikit/remote']);
  assert.deepEqual(lines, ['digikit/remote: already on the card', 'already enabled']);
});

test('a loaded module whose file on the card was replaced by a different build is selected again and restarted', async () => {
  const d = new Fake();
  d.card.add('modules/remote.dkm');
  d.card.add('modules/debug.dkm');
  d.stale.add('digikit/debug');
  d.now = ['digikit/remote', 'digikit/debug'];
  const lines = await installDefaults(d, ['digikit/remote', 'digikit/debug']);
  assert.deepEqual(d.calls, ['build', 'wait', 'upload digikit/remote', 'upload digikit/debug', 'select', 'restart']);
  assert.deepEqual(lines, [
    'digikit/remote: already on the card',
    'digikit/debug: uploaded',
    'enabled digikit/debug (restarted once)',
  ]);
});

test('no ticked module: nothing is asked of the device', async () => {
  const d = new Fake();
  assert.deepEqual(await installDefaults(d, []), []);
  assert.deepEqual(d.calls, []);
});

test('a failed upload names the module and stops before the selection', async () => {
  const d = new Fake();
  d.failUpload = 'digikit/debug';
  await assert.rejects(installDefaults(d, ['digikit/remote', 'digikit/debug']), (e: unknown) => {
    assert.ok(e instanceof DefaultModuleError);
    assert.equal(e.id, 'digikit/debug');
    assert.equal(e.message, 'digikit/debug: E_NO_SPACE');
    return true;
  });
  assert.ok(!d.calls.includes('select'));
});

test('a source-only library entry is built, then installed as a default module', async () => {
  const d = new Fake();
  d.sourceOnly.add('digikit/debug');
  const lines = await installDefaults(d, ['digikit/remote', 'digikit/debug']);
  assert.equal(d.calls[0], 'build');
  assert.ok(d.card.has('modules/debug.dkm'));
  assert.equal(lines.at(-1), 'enabled digikit/remote, digikit/debug (restarted once)');
});

test('a module that does not build fails before anything is sent, with the reason', async () => {
  const d = new Fake();
  d.sourceOnly.add('digikit/debug');
  d.failBuild['digikit/debug'] = 'linker error';
  await assert.rejects(
    installDefaults(d, ['digikit/remote', 'digikit/debug']),
    /digikit\/debug: it did not build: linker error/,
  );
  assert.deepEqual(d.calls, ['build']);
});

test('a module that does not load after the restart is reported', async () => {
  const d = new Fake();
  d.loadsAfterRestart = false;
  await assert.rejects(installDefaults(d, ['digikit/remote']), /digikit\/remote: it is not loaded after the restart/);
});

test('a selection that cannot be written does not stop the install: the runtime restarts and the reason is a warning', async () => {
  const d = new Fake();
  d.blocked = 'Boot selection not changed: a.dkm is on the card twice: x, y.';
  const warned: string[] = [];
  const lines = await installDefaults(d, ['digikit/remote'], undefined, { warn: (t) => warned.push(t) });
  assert.deepEqual(d.calls, ['build', 'wait', 'upload digikit/remote', 'select', 'restart']);
  assert.deepEqual(warned, [d.blocked]);
  assert.deepEqual(lines, ['digikit/remote: uploaded', d.blocked]);
});

test('the Custom boot screen toggle picks the patch set that adds core/introblank', () => {
  assert.equal(patchSetFor(false), 'device');
  assert.equal(patchSetFor(true), 'device-introblank');
});

test('waitForRuntime asks again until a runtime answers, and gives up with the last reason', async () => {
  let t = 0;
  const now = () => t;
  const sleep = async (ms: number) => void (t += ms);
  const answers: (() => { runtime: number })[] = [
    () => {
      throw new Error('no reply from the device');
    },
    () => ({ runtime: 0 }),
    () => ({ runtime: 5 }),
  ];
  let i = 0;
  await waitForRuntime({ info: async () => answers[i++]!() as never }, { ms: 10_000, everyMs: 1000 }, sleep, now);
  assert.equal(i, 3);
  assert.equal(t, 2000);
  await assert.rejects(
    waitForRuntime(
      {
        info: async () => {
          throw new Error('no reply from the device');
        },
      },
      { ms: 3000, everyMs: 1000 },
      sleep,
      now,
    ),
    /does not answer INFO within 3 s \(no reply from the device\)/,
  );
  await assert.rejects(
    waitForRuntime(
      {
        info: async () => {
          throw new DkError({ error: 'cancelled', kind: 'cancelled' });
        },
      },
      { ms: 3000, everyMs: 1000 },
      sleep,
      now,
    ),
    DkError,
  );
});

test('supportsIn: a module runs on the devices of its ports, on any with no ports, and an unknown module is left to the install', () => {
  const texts = ['[module]\nid = "x/one"\nports = ["dt2-1.17", "dn2-1.12"]\n', '[module]\nid = "x/any"\n'];
  assert.equal(supportsIn(texts, 'x/one', 'dn2'), true);
  assert.equal(supportsIn(texts, 'x/one', 'st'), false);
  assert.equal(supportsIn(texts, 'x/any', 'st'), true);
  assert.equal(supportsIn(texts, 'x/none', 'st'), true);
});
