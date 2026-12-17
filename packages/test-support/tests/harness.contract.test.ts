// The host contract of the device harness: every verb a device test calls on the session, driven against a fake daemon that speaks the control
// protocol (`FakeDaemon`), with no emulator and no firmware. It is what a harness edit runs instead of every device test that imports the
// harness (docs/TESTING.md "Harness edits"); the emulator launch, the rig, card building and write safety need a daemon and stay with the
// four-device-run basic device check. Each case asserts what the verb sends the daemon and what the caller sees, and one failure of the verb.
import assert from 'node:assert/strict';
import { chmodSync, mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, test } from 'vitest';
import { EventTimeout, poolOf } from '@digi/dk-session';
import { RpcError } from '@digi/control-client';
import { supervisor } from '@digi/control-client';
import { spawnDaemon } from '@digi/control-client/daemon';
import { FakeDaemon } from '../src/fakes/fake-daemon.ts';
import { MS, word } from '../src/index.ts';
import { Session } from '../src/device/index.ts';
import { startNoProgressWatchdog } from '../src/emulator/watchdog.ts';
import { rpc } from '../src/guest/guest-access.ts';
import { emulatorDk, pollEmulated } from '../src/rig/waits.ts';
import { withWaitApi } from '../src/rig/wait-api.ts';

let daemon: FakeDaemon;
const sessions: Session[] = [];
beforeEach(async () => {
  daemon = await FakeDaemon.start();
});
afterEach(async () => {
  for (const s of sessions.splice(0)) await s.detach();
  await daemon.close();
});

const attach = async (options: { runtime?: object } = {}) => {
  const session = await Session.attach({ device: 'dn2', firmware: 'fake', ...options }, daemon.runDir);
  sessions.push(session);
  return session;
};
const runtimeOf = (session: Session) => withWaitApi({ session, dk: emulatorDk(session), close: () => session.close() });

test('restart: a stock session restarts the daemon, steps 300 ms and forgets the events before it; a runtime session refuses', async () => {
  const session = await attach();
  daemon.emit({ kind: 'fault', message: 'before the restart' });
  await session.restart();
  assert.deepEqual(daemon.of('restart')[0]?.params, { auto_no: true });
  assert.equal(daemon.of('step').at(-1)?.params.instructions, 300 * MS);
  assert.deepEqual(await session.faults(), []);
  const runtime = await attach({ runtime: {} });
  await assert.rejects(() => runtime.restart(), /runtime sessions require a fresh daemon/);
});

test('boot and event waits: the wait ends on the firmware-ready event, and a missing event fails in emulated time', async () => {
  const rt = runtimeOf(await attach());
  const events = await rt.listen({ fromBoot: true });
  await events.until('FW_READY');
  const before = daemon.elapsed;
  await assert.rejects(() => events.until('UPLOAD', () => true, { withinMs: 400 }), EventTimeout);
  assert.ok(daemon.elapsed - before >= 400 * MS, 'the failed wait passed its 400 ms in emulated time, not wall time');
});

test('ui inputs: a tap and a turn send the panel codes, and each `until` kind waits for its own condition', async () => {
  const session = await attach();
  const rt = runtimeOf(await attach());
  await rt.listen({ fromBoot: true });
  await rt.ui.tap('PLAY', { until: { event: 'FW_READY' } });
  const tap = daemon.of('input.tap').at(-1)!;
  assert.equal(tap.params.code, session.key('PLAY'));
  assert.equal(tap.params.hold, 20 * MS);
  await rt.ui.turn('ENC A', 2, { until: { ms: 5, why: 'contract' } });
  assert.equal(daemon.of('input.turn').at(-1)?.params.detents, 2);
  // drained: waits until the daemon has taken the inputs (input_pending counts down)
  daemon.pending = 3;
  await rt.ui.wait({ drained: true });
  assert.equal(daemon.pending, 0);
  // state: ends on the first value `done` accepts, fails with the caller's text in emulated time
  let reads = 0;
  await rt.ui.wait({ state: async () => ++reads, done: (n) => n >= 3 });
  assert.equal(reads, 3);
  await assert.rejects(
    () => rt.ui.wait({ state: async () => 0, done: Boolean, withinMs: 200, what: 'a flag' }),
    /a flag/,
  );
  // an event wait before `listen` is a harness misuse, not a timeout
  await assert.rejects(() => runtimeOf(session).ui.wait({ event: 'FW_READY' }), /call rt\.listen\(\) before waiting/);
});

test('press and turn: a chord holds all but the last key, taps the last and releases the held ones', async () => {
  const session = await attach();
  await session.press(['FUNC', 'PLAY']);
  assert.deepEqual(
    daemon.calls
      .filter((c) => c.method.startsWith('input.'))
      .map((c) => `${c.method}:${c.params.down === undefined ? '' : c.params.down === true}`),
    ['input.button:true', 'input.tap:', 'input.button:false'],
  );
  await session.turn('ENC A', -1);
  assert.equal(daemon.of('input.turn').at(-1)?.params.detents, -1);
  await assert.rejects(() => session.press([]), /empty key list/);
});

test('guest memory: a word reads from the daemon, an unmapped address fails, and a poll ends on its value or on emulated time', async () => {
  const session = await attach();
  daemon.words.set(0x2000, 0xdeadbeef);
  assert.equal(await word(session, 0x2000), 0xdeadbeef);
  await assert.rejects(() => word(session, 0x2004), /0x2004 is not mapped/);
  daemon.msPerRead = 40; // a running emulator: time passes between status reads
  let n = 0;
  const seen = await pollEmulated(
    session,
    async () => ++n,
    (v) => v === 3,
    { emulatedMs: 1000, message: 'a counter', intervalMs: 5 },
  );
  assert.equal(seen, 3);
  await assert.rejects(
    () => pollEmulated(session, async () => 0, Boolean, { emulatedMs: 300, message: 'never set', intervalMs: 5 }),
    /never set/,
  );
});

test('modules: the loaded list and the capacity pools come back through the emulator USB', async () => {
  const session = await attach();
  const dk = emulatorDk(session);
  daemon.device.loaded = ['mod:a'];
  assert.deepEqual(
    (await dk.modules()).map((m) => m.name),
    ['mod:a'],
    'the loaded list',
  );
  const pools = await dk.capacity();
  assert.equal(poolOf(pools, 'core.arena')?.limit, daemon.device.arenaLimit, 'the capacity reports the arena pool');
  assert.deepEqual(daemon.device.seen.filter((c) => c === 'MODULES' || c === 'CAPACITY').slice(-2), [
    'MODULES',
    'CAPACITY',
  ]);
  assert.ok(daemon.of('midi.usb.in').length > 0, 'the requests went through the daemon, not around it');
});

test('fault reporting: a guest fault during a wait is recorded and rethrown, and expectNoFault names a CPU fault and a halt', async () => {
  const session = await attach();
  await session.expectNoFault('a clean start');
  daemon.errors.set('step', { code: 6, message: 'guest fault', data: { pc: 0x42 } });
  await assert.rejects(
    () => session.wait(5),
    (e) => e instanceof RpcError && e.code === 6,
  );
  daemon.errors.delete('step');
  assert.deepEqual(
    (await session.faults()).map((e) => e.kind),
    ['fault'],
  );
  await assert.rejects(() => session.expectNoFault('after the step'), /fault at after the step/);
});

test('fault reporting: a CPU fault in the status fails expectNoFault with the error and the PC', async () => {
  const session = await attach();
  daemon.cfError = 'bus error';
  await assert.rejects(() => session.expectNoFault(), /cf fault: bus error pc=1000/);
});

test('live jobs: load, unload and reload queue the job, wait for it and leave the module list as the result says', async () => {
  const dk = emulatorDk(await attach());
  daemon.device.loaded = ['mod:a'];
  assert.deepEqual(await dk.loadAndWait('b'), { result: 0, unloaded: false });
  assert.deepEqual(
    (await dk.modules()).map((m) => m.name),
    ['mod:a', 'mod:b'],
    'the load added the module',
  );
  assert.deepEqual(await dk.reloadAndWait('b'), { result: 0, unloaded: true });
  assert.deepEqual(await dk.unloadAndWait('a'), { result: 0, unloaded: true });
  assert.deepEqual(
    (await dk.modules()).map((m) => m.name),
    ['mod:b'],
    'the unload removed it, the reload kept the other',
  );
  assert.deepEqual(
    daemon.device.seen.filter((c) => c.endsWith('LOAD')),
    ['LOAD', 'RELOAD', 'UNLOAD'],
  );
  // refusals before any job: a load of a loaded path, an unload or reload of one that is not
  await assert.rejects(() => dk.loadAndWait('b'), /E_LOADED/);
  await assert.rejects(() => dk.unloadAndWait('a'), /E_NOT_FOUND/);
  await assert.rejects(() => dk.reloadAndWait('a'), /E_NOT_FOUND/);
  // a failed job reports its result and leaves the module list as it was
  daemon.device.jobResult = -5;
  assert.equal((await dk.loadAndWait('c')).result, -5);
  assert.deepEqual(
    (await dk.modules()).map((m) => m.name),
    ['mod:b'],
  );
});

test('watchdog: a free emulator whose counters stand still is closed, the pending calls fail with the reason', async () => {
  const session = await attach();
  daemon.mode = 'free';
  daemon.silent.add('never-answered');
  const pending = session.client.call('never-answered').catch((e: Error) => e);
  const dog = startNoProgressWatchdog(session, { intervalMs: 10, stalledPolls: 3, log: () => {} });
  const failure = await pending;
  assert.match(String((failure as Error).message), /no emulated progress in 3 answered status polls/);
  assert.match(dog.tripped ?? '', /no emulated progress/);
  assert.match(String(session.client.closedReason?.message), /no emulated progress/);
  dog.stop();
});

test('quit through the supervisor: closing a spawned daemon sends quit and waits for its exit', async () => {
  const dir = mkdtempSync(path.join(tmpdir(), 'digi-fake-bin-'));
  const script = (name: string, onQuit: string) => {
    const file = path.join(dir, name);
    writeFileSync(
      file,
      `#!${process.execPath}
const net = require('node:net'), fs = require('node:fs'), path = require('node:path');
const runDir = process.argv[process.argv.indexOf('--run-dir') + 1];
const socket = path.join(runDir, 'd.sock');
process.on('SIGTERM', () => {});
net.createServer((c) => {
  c.setEncoding('utf8');
  c.on('data', (t) => { for (const l of t.split('\\n').filter(Boolean)) {
    const r = JSON.parse(l);
    c.write(JSON.stringify({ jsonrpc: '2.0', id: r.id, result: r.method === 'hello' ? { schema_version: 1 } : {} }) + '\\n');
    if (r.method === 'quit') { ${onQuit} }
  } });
}).listen(socket, () => fs.writeFileSync(path.join(runDir, 'current.json'), JSON.stringify({ socket })));
`,
    );
    chmodSync(file, 0o755);
    return file;
  };
  const polite = await spawnDaemon({
    binary: script('polite', 'setTimeout(() => process.exit(0), 20);'),
    runDir: path.join(dir, 'a'),
  });
  await polite.close();
  assert.equal(supervisor.running(polite.process), false);
  assert.equal(polite.process.exitCode, 0, 'it left on its own after the quit');
});

test('rpc: a guest-access call sends the method and its params to the daemon and returns the answer; an error answer rejects', async () => {
  const session = await attach();
  assert.equal((await rpc<{ mode: string }>(session, 'status')).mode, 'paused');
  daemon.errors.set('mem.cf.peek', { code: -32000, message: 'unmapped' });
  await assert.rejects(() => rpc(session, 'mem.cf.peek', { address: 4 }), RpcError);
  assert.deepEqual(daemon.of('mem.cf.peek')[0]?.params, { address: 4 });
});
