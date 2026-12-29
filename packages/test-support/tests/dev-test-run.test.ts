import assert from 'node:assert/strict';
import { test } from 'vitest';
import { parseDevArgs } from '../src/dev/args.ts';
import { changedSince, preludeDecision, runPrelude, type PreludeIo, type PreludeStamp } from '../src/dev/prelude.ts';
import { refuseFreshBoot } from '../src/dev/kept-test.ts';
import { halfOf, runTest, type NxTarget, type TestRunIo } from '../src/dev/test-run.ts';

/** Two placeholder device ids: the code under test only matches them against target names. */
const A = 'dev-a';
const B = 'dev-b';
const FILE = 'modules/tool/digikit/usb-fast/tests/usb-fast-mode.device.test.ts';
const half = (name: string, file = FILE): Record<string, NxTarget> => ({
  [name]: {
    options: {
      command: `node tools/devtools/emu-slot.mjs -- pnpm --filter @digi/regression test:runtime ../../${file}`,
      env: { DIGI_DEVICE: A, DIGI_COVERAGE_OUT: 'dist/coverage/x', DIGI_EMU_DSP: 'zero' },
    },
  },
});

test('the half of a test file is the target whose command runs that file; the coverage output is not carried', () => {
  const found = halfOf(half(`test-device--usb-fast-mode--${A}`), FILE, A);
  assert.deepEqual(found, {
    target: `test-device--usb-fast-mode--${A}`,
    script: 'test:runtime',
    env: { DIGI_DEVICE: A, DIGI_EMU_DSP: 'zero' },
  });
  // a project with one test file has no file suffix in its targets
  assert.equal(halfOf(half(`test-device--${A}`), FILE, A).target, `test-device--${A}`);
  // the half of another file is not this file's
  assert.throws(
    () => halfOf(half(`test-device--usb-fast-mode--${A}`, 'other.device.test.ts'), FILE, A),
    new RegExp(`no ${A} half`),
  );
  assert.throws(() => halfOf({}, FILE, B), new RegExp(`no ${B} half`));
});

function fakeTestIo() {
  const calls: string[] = [];
  const logged: string[] = [];
  let locked = false;
  const io: TestRunIo = {
    projectOf: () => 'digikit/usb-fast',
    targets: async () => half(`test-device--usb-fast-mode--${A}`),
    build: async (p, t) => (calls.push(`build ${p}:${t}`), 0),
    vitest: async (script, file, env) => (calls.push(`vitest ${script} ${file} kept=${env.DIGI_KEPT_TEST}`), 0),
    lock: async () => ((locked = true), () => (locked = false)),
    stop: async () => [],
    watchLog: async () => ({ finish: async () => ({ lines: [] }) }),
    log: (line) => void logged.push(line),
  };
  return { io, calls, logged, locked: () => locked };
}

test('--test builds the half first, then runs its vitest on the kept daemon and gives the lock back', async () => {
  const t = fakeTestIo();
  assert.equal(await runTest({ file: FILE, device: A, stop: false, expect: new Set() }, t.io), 0);
  assert.deepEqual(t.calls, [
    `build digikit/usb-fast:test-device--usb-fast-mode--${A}`,
    `vitest test:runtime ${FILE} kept=1`,
  ]);
  assert.equal(t.locked(), false);
});

test("--test prints the log lines at its end and the test's own result is the exit code", async () => {
  const t = fakeTestIo();
  t.io.watchLog = async () => ({ finish: async () => ({ lines: ['error   #4 MOD_LOAD'], file: '/out/test-log.txt' }) });
  assert.equal(await runTest({ file: FILE, device: A, stop: false, expect: new Set() }, t.io), 0);
  assert.deepEqual(t.logged.slice(-2), ['error   #4 MOD_LOAD', 'log /out/test-log.txt']);
  t.io.vitest = async () => 3;
  assert.equal(await runTest({ file: FILE, device: A, stop: false, expect: new Set() }, t.io), 3);
});

test('--test runs nothing when the dependencies fail to build', async () => {
  const t = fakeTestIo();
  t.io.build = async () => 1;
  await assert.rejects(runTest({ file: FILE, device: A, stop: false, expect: new Set() }, t.io), /failed to build/);
  assert.deepEqual(t.calls, []);
});

test('--test takes a file and a device only', () => {
  assert.equal(parseDevArgs(['--test', FILE]).test, FILE);
  assert.throws(() => parseDevArgs(['--test', FILE, '--keys', 'tap:NO']), /file and --device only/);
  assert.throws(() => parseDevArgs(['--test', FILE, '--device', `${A},${B}`]), /one device/);
});

const stamp = (head: string, dirty: Record<string, string> = {}): PreludeStamp => ({ head, dirty });

test('the files that changed since the stamp: commits, and dirty files whose signature changed, appeared or went', () => {
  const before = stamp('a', { 'x.c': '1:1', 'y.c': '2:2' });
  const now = stamp('b', { 'x.c': '1:1', 'y.c': '2:3', 'z.c': '3:3' });
  assert.deepEqual(changedSince(before, now, ['c.rs']), ['c.rs', 'y.c', 'z.c']);
  // a dirty file that was committed or reverted is a change too
  assert.deepEqual(changedSince(before, stamp('a', { 'x.c': '1:1' }), []), ['y.c']);
});

test('the prelude runs unless every changed file is one it cannot build from', () => {
  assert.equal(preludeDecision(undefined, [], true).run, true);
  assert.equal(preludeDecision(stamp('a'), [], false).run, true);
  const oneC = preludeDecision(stamp('a'), ['modules/m/a/src/module.c'], true);
  assert.equal(oneC.run, false);
  assert.equal(
    preludeDecision(stamp('a'), ['modules/m/a.c', 'docs/TESTING.md', 'packages/test-support/src/dev/cli.ts'], true).run,
    false,
  );
  assert.match(
    preludeDecision(stamp('a'), ['modules/m/a.c', 'runtime/core/x.c'], true).why,
    /runtime\/core\/x\.c changed/,
  );
  assert.equal(preludeDecision(stamp('a'), ['packages/emulator/control/src/lib.rs'], true).run, true);
});

function fakePrelude(tree: PreludeStamp, saved?: PreludeStamp) {
  const calls: string[] = [];
  let stored = saved;
  const io: PreludeIo = {
    readStamp: () => stored,
    writeStamp: (s) => ((stored = s), void calls.push('stamp')),
    tree: async () => tree,
    committedSince: async () => [],
    outputsPresent: () => true,
    nx: async () => (calls.push('nx'), 0),
    log: () => {},
  };
  return { io, calls };
}

test('a prelude that ran stamps the tree, so the next call with only module edits skips Nx', async () => {
  const first = fakePrelude(stamp('a'));
  await runPrelude(first.io);
  assert.deepEqual(first.calls, ['nx', 'stamp']);
  const next = fakePrelude(stamp('a', { 'modules/m/a.c': '1:2' }), stamp('a'));
  await runPrelude(next.io);
  assert.deepEqual(next.calls, []);
  const forced = fakePrelude(stamp('a'), stamp('a'));
  await runPrelude(forced.io, true);
  assert.deepEqual(forced.calls, ['nx', 'stamp']);
});

test('a failed prelude stamps nothing and fails the call', async () => {
  const t = fakePrelude(stamp('a'));
  t.io.nx = async () => 1;
  await assert.rejects(runPrelude(t.io), /prelude failed/);
  assert.deepEqual(t.calls, []);
});

test('under --test a restart or reset of the guest refuses; a normal run does not', () => {
  assert.throws(() => refuseFreshBoot('rig.restart', { DIGI_KEPT_TEST: '1' }), /needs a fresh daemon by its nature/);
  refuseFreshBoot('rig.restart', {});
});
