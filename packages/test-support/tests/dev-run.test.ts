import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, test } from 'vitest';
import { closureOf, type ModuleManifest } from '../src/emulator/module-manifests.ts';
import { assertDspMode, runDevice, withDebugModule, type BootArgs, type DevIo } from '../src/dev/run.ts';
import { describe } from '../src/dev/report.ts';
import { readState } from '../src/dev/kept.ts';
import type { DevRequest } from '../src/dev/request.ts';
import { fakeEmu, type FakeEmu } from './dev-fakes.ts';

let dir: string;
beforeEach(() => {
  dir = fs.mkdtempSync(path.join(os.tmpdir(), 'digi-run-'));
});
afterEach(() => fs.rmSync(dir, { recursive: true, force: true }));

const manifests: Record<string, ModuleManifest> = Object.fromEntries(
  [
    { id: 'core/ui', category: 'core', type: 'framework', objects: [{ place: 'cf.expansion' }] },
    {
      id: 'test/ui-demo',
      category: 'content',
      type: 'tool',
      objects: [{ place: 'cf.expansion' }],
      requires: ['core/ui'],
    },
    { id: 'digikit/debug', category: 'content', type: 'tool', objects: [{ place: 'cf.expansion' }], requires: [] },
    { id: 'test/sine', category: 'content', type: 'machine', objects: [{ place: 'dsp.l2' }] },
  ].map((m) => [m.id, { dir: `/m/${m.id}`, requires: [], ...m }]),
);
const read = (id: string) => manifests[id]!;

interface World {
  io: DevIo;
  log: string[];
  patchkit: string[][];
  boots: BootArgs[];
  /** The emulator that `attach` answers with, or undefined for none. */
  running: FakeEmu | undefined;
  unlocked: number;
  /** What the next `patchkit pack` writes: another text is another module file. */
  setPacked(text: string): void;
}

function world(): World {
  const w: World = {
    log: [],
    patchkit: [],
    boots: [],
    running: undefined,
    unlocked: 0,
    setPacked: (v) => void (packed = v),
    io: undefined as unknown as DevIo,
  };
  let packed = 'one';
  w.io = {
    manifest: read,
    patchSets: () => ({ emulator: ['core/ui'] }),
    closure: (roots) => closureOf(roots, read),
    async patchkit(args) {
      w.patchkit.push(args);
      if (args[0] === 'build' && args.includes('--status'))
        return { stdout: JSON.stringify(Object.fromEntries(args.slice(1, -1).map((f) => [f, 'unchanged']))) };
      if (args[0] === 'pack')
        fs.writeFileSync(args[args.indexOf('-o') + 1]!, args[1] === 'digikit/debug' ? 'debug' : `module ${packed}`);
      return { stdout: '' };
    },
    runDirFor: (request, mode) => path.join(dir, `${request.device}-${mode}`),
    workDir: (runDir) => {
      fs.mkdirSync(runDir, { recursive: true });
      return runDir;
    },
    lock: async () => () => void w.unlocked++,
    answers: async () => w.running !== undefined,
    quit: async () => {
      w.log.push('quit');
      w.running = undefined;
    },
    attach: async () => w.running,
    async boot(args) {
      w.boots.push(args);
      w.running = fakeEmu({ dsp: args.dsp });
      return w.running;
    },
    buildCard: async () => '/card.img',
    logMemory: () => ({ load: async () => undefined, save: async () => undefined }),
    saveLog: () => undefined,
    now: (() => {
      let t = 0;
      return () => (t += 500);
    })(),
    log: (line) => w.log.push(line),
  };
  return w;
}

const request = (over: Partial<DevRequest> = {}): DevRequest => ({
  device: 'dn2',
  target: 'test/ui-demo',
  store: [],
  trace: false,
  ...over,
});
const options = () => ({ steps: [{ action: 'shot', name: 'main' }], out: path.join(dir, 'shots') });

test('the first call boots a kept daemon on the card of the plan and records what it runs', async () => {
  const w = world();
  const report = await runDevice(request(), options(), w.io);
  assert.equal(report.path, 'boot');
  assert.equal(report.reason, 'no kept daemon');
  assert.equal(report.startedDaemon, true);
  assert.equal(report.dsp, 'link');
  assert.deepEqual(
    w.boots.map((b) => [b.patchSet, b.cardImage, b.dsp]),
    [['emulator', '/card.img', 'link']],
  );
  assert.deepEqual(
    w.patchkit.map((a) => a[0]),
    ['build', 'pack', 'pack', 'services'],
  );
  assert.ok(fs.existsSync(path.join(dir, 'shots/dn2/main.png')));
  assert.deepEqual(Object.keys(readState(w.boots[0]!.runDir)!.card.modules), [
    'modules/tool/test-ui-demo.dkm',
    'modules/tool/digikit-debug.dkm',
  ]);
  assert.ok(w.running!.calls.includes('detach'));
  assert.equal(w.unlocked, 1);
  assert.match(
    describe(report),
    /^dn2: DSP link; boot \(no kept daemon\)\n {4}link mode: no DSP code runs.*\n {4}rebuilt nothing; daemon started;/,
  );
});

test('the debug module is on every card unless the target or the store names it', () => {
  assert.deepEqual(withDebugModule([], []), ['digikit/debug']);
  assert.deepEqual(withDebugModule(['test/sine'], ['test/other*']), ['test/sine', 'digikit/debug']);
  assert.deepEqual(withDebugModule(['digikit/debug', 'test/sine'], []), ['digikit/debug', 'test/sine']);
  assert.deepEqual(withDebugModule([], ['digikit/debug*']), []);
});

test('the log of the call is in the report: an error that is not expected fails it, a named kind does not', async () => {
  // the module is refused while the call runs: its event is in the log from the second INFO on (the end of the call)
  const refusal = () => {
    let infos = 0;
    return {
      info: async () => {
        infos++;
        return { log_sink: true, safe_mode: false } as never;
      },
      logPage: async (from: number) =>
        (infos < 2
          ? [0, 0, []]
          : [
              2,
              2,
              [{ seq: 2, time: 30, kind: 5, flags: 1, args: [0, 0xffffffd0, 0x64656275, 0x67000000, 0] }].filter(
                (e) => e.seq >= from,
              ),
            ]) as never,
    };
  };
  const w = world();
  w.io.boot = async (args) => (w.running = Object.assign(fakeEmu({ dsp: args.dsp }), { log: refusal() }));
  const report = await runDevice(request(), { ...options(), expect: new Set() }, w.io);
  assert.deepEqual(
    report.log.failing.map((f) => f.kind),
    ['MOD_LOAD'],
  );
  assert.match(describe(report), /error +#2 .*MOD_LOAD/);
  w.running = undefined;
  const expected = await runDevice(request(), { ...options(), expect: new Set(['MOD_LOAD']) }, w.io);
  assert.deepEqual(expected.log.failing, []);
});

test('a second call finds the daemon and reloads the changed module without a boot', async () => {
  const w = world();
  await runDevice(request(), options(), w.io);
  const first = w.running!;
  first.calls.length = 0;
  w.setPacked('two');
  const report = await runDevice(request(), options(), w.io);
  assert.equal(report.path, 'modules');
  assert.deepEqual(report.modules, ['modules/tool/test-ui-demo.dkm']);
  assert.equal(report.startedDaemon, false);
  assert.equal(w.boots.length, 1);
  assert.deepEqual(
    first.calls.filter((c) => !c.startsWith('tap')),
    ['dev.reload', 'put modules/tool/test-ui-demo.dkm 10', 'reload modules/tool/test-ui-demo.dkm', 'detach'],
  );
  assert.equal(
    readState(w.boots[0]!.runDir)!.running.modules['modules/tool/test-ui-demo.dkm'],
    readState(w.boots[0]!.runDir)!.card.modules['modules/tool/test-ui-demo.dkm'],
  );
});

test('a refused reload stops the kept daemon and boots, and the report says why', async () => {
  const w = world();
  await runDevice(request(), options(), w.io);
  const first = w.running!;
  first.moduleResult = { reloaded: [], refused: [{ path: 'modules/tool/test-ui-demo.dkm', result: -87 }] };
  w.setPacked('two');
  const report = await runDevice(request(), options(), w.io);
  assert.equal(report.path, 'boot');
  assert.match(report.fellBack ?? '', /DSP loader holds a module/);
  assert.equal(report.reason, undefined);
  assert.equal(report.startedDaemon, true);
  assert.ok(first.calls.includes('stop'));
  assert.equal(w.boots.length, 2);
});

test('the crash that made a reload fall back to a boot is reported before the daemon is stopped and fails the call', async () => {
  const w = world();
  await runDevice(request(), options(), w.io);
  const first = w.running!;
  first.moduleResult = { reloaded: [], refused: [{ path: 'modules/tool/test-ui-demo.dkm', result: -87 }] };
  // the crash is logged while the reload runs
  const crash = { seq: 5, time: 40, kind: 12, flags: 1, args: [0x1000, 4, 0, 0, 0] };
  Object.assign(first, {
    log: {
      info: async () => ({ log_sink: true, safe_mode: false }) as never,
      logPage: async (from: number) =>
        (first.calls.includes('dev.reload') ? [5, 5, [crash].filter((e) => e.seq >= from)] : [0, 0, []]) as never,
    },
  });
  w.setPacked('two');
  const lines: string[] = [];
  w.io.log = (l) => void lines.push(l);
  const report = await runDevice(request(), options(), w.io);
  assert.equal(report.path, 'boot');
  assert.ok(
    lines.some((l) => /error .*CRASH_FOUND/.test(l)),
    lines.join('\n'),
  );
  assert.deepEqual(
    report.log.failing.map((f) => f.kind),
    ['CRASH_FOUND'],
  );
});

test('a card without the debug module log is an error of the call, expectable by DEBUG_MODULE', async () => {
  const w = world();
  w.io.boot = async (args) =>
    (w.running = Object.assign(fakeEmu({ dsp: args.dsp }), {
      log: {
        info: async () => ({ log_sink: false, safe_mode: false }) as never,
        logPage: async () => [0, 0, []] as never,
      },
    }));
  const report = await runDevice(request(), options(), w.io);
  assert.deepEqual(
    report.log.failing.map((f) => f.kind),
    ['DEBUG_MODULE'],
  );
  w.running = undefined;
  const expected = await runDevice(request(), { ...options(), expect: new Set(['DEBUG_MODULE']) }, w.io);
  assert.deepEqual(expected.log.failing, []);
});

test('--boot ends the kept daemon and boots clean, without asking it to reload', async () => {
  const w = world();
  await runDevice(request(), options(), w.io);
  const first = w.running!;
  first.calls.length = 0;
  const report = await runDevice(request(), { ...options(), boot: true }, w.io);
  assert.equal(report.path, 'boot');
  assert.equal(report.reason, 'boot forced (--boot)');
  assert.ok(w.log.includes('quit'));
  assert.ok(!first.calls.includes('dev.reload'));
  assert.equal(w.boots.length, 2);
});

test('a runtime that changed is a byte swap of the kept daemon, with the swap in the report', async () => {
  const w = world();
  await runDevice(request(), options(), w.io);
  w.running!.reloads = [{ path: 'swap', ranges: 2, bytes: 640, owners: ['core/ui'], ms: 12 }];
  const report = await runDevice(request(), options(), w.io);
  assert.equal(report.path, 'swap');
  assert.equal(report.runtime?.bytes, 640);
  assert.match(describe(report), /swap 2 ranges 640 bytes \(core\/ui\)/);
  assert.equal(w.boots.length, 1);
});

test('a reload path the tool does not know is shown in the report text', async () => {
  const w = world();
  const report = await runDevice(request(), options(), w.io);
  Reflect.set(report, 'path', 'later'); // a newer daemon's answer
  assert.match(describe(report), /; later unknown result later/);
});

test('a machine runs on link by default; the SHARC only when asked, with the reason in the report', async () => {
  const w = world();
  const report = await runDevice(request({ target: 'test/sine' }), options(), w.io);
  assert.equal(report.dsp, 'link');
  assert.equal(w.boots[0]!.dsp, 'link');
  const asked = await runDevice(
    request({ target: 'test/sine' }),
    { ...options(), dsp: 'sharc', why: 'listens to the voice' },
    world().io,
  );
  assert.equal(asked.dsp, 'sharc');
  assert.match(describe(asked), /^dn2: DSP sharc \(listens to the voice\); /);
  assert.doesNotMatch(describe(asked), /link mode/);
});

test('a daemon in another mode than the run directory names is an error', async () => {
  const w = world();
  w.running = fakeEmu({ dsp: 'zero' });
  await assert.rejects(runDevice(request(), options(), w.io), /expected DSP link/);
  assert.equal(w.unlocked, 1);
  assert.ok(w.running.calls.includes('detach'));
});

test('a device without a DSP boots cold on the default and refuses any explicit --dsp', async () => {
  const w = world();
  const report = await runDevice(request({ device: 'st' }), options(), w.io);
  assert.equal(report.dsp, 'cold');
  for (const dsp of ['link', 'sharc', 'zero'] as const)
    await assert.rejects(
      runDevice(request({ device: 'st' }), { ...options(), dsp }, world().io),
      /no DSP mode to choose/,
    );
});

test('the status of a daemon must agree with its mode', () => {
  assertDspMode({ dsp: 'zero', audio: null }, 'zero');
  assertDspMode({ dsp: 'sharc', audio: {} }, 'sharc');
  assertDspMode({ dsp: 'peer', audio: {} }, 'cold');
  assert.throws(() => assertDspMode({ dsp: 'sharc', audio: {} }, 'cold'), /expected DSP/);
  for (const status of [{ dsp: 'zero', audio: {} }, { dsp: 'sharc', audio: null }, {}])
    assert.throws(() => assertDspMode(status, 'zero'), /expected DSP/);
});

test('--require-fresh refuses before any build, reload or stop when a daemon already answers', async () => {
  const w = world();
  await runDevice(request(), options(), w.io);
  const first = w.running!;
  first.calls.length = 0;
  w.patchkit.length = 0;
  await assert.rejects(
    runDevice(request(), { ...options(), requireFresh: true }, w.io),
    /already answers in .*require-fresh/,
  );
  assert.deepEqual(first.calls, []);
  assert.deepEqual(w.patchkit, []);
  assert.ok(!w.log.includes('quit'));
  assert.equal(w.running, first, 'the daemon was left running');
  // with no daemon the call goes through
  w.running = undefined;
  assert.equal((await runDevice(request(), { ...options(), requireFresh: true }, w.io)).startedDaemon, true);
});
