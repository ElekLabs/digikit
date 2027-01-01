import fs from 'node:fs';
import path from 'node:path';
import { emulatorClock, waitClock } from '@digi/test-support';
import { be32, decodeFault, readSettingsRecord, settingsValue } from '@digi/dk-session';
import { CMD, LOG_KIND } from '@digi/dk-session/gen_proto';
import { expect } from 'vitest';
import type { PatchedSession, TestRuntime } from '@digi/test-support/device/test-runtime';
import { liveArtifacts, record } from '@digi/regression/runtime/artifacts.ts';
import { installWithDebug } from '@digi/regression/runtime/debug-install.ts';
import { setTrackMachine } from '@digi/regression/runtime/panel-waits.ts';
import { frames, runToFrame } from '@digi/regression/runtime/dsp-state.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { expectRuntimeReady } from '@digi/regression/runtime/ready.ts';
import { runtimeTests } from '@digi/regression/runtime/runtime-tests.ts';
import { readCrashSeen, RING_SYMBOLS } from '@digi/regression/runtime/runtime-menu.ts';
import { planSymbol, prepareRuntimePlan } from '@digi/regression/runtime/runtime-plan.ts';
import { expectNoDebugModule, waitForSafeMode, waitForSafeUi } from './fault-trace-support.ts';

const SOURCE_SHIFT = 8;
/** The watch declares a stop after 4500 blocks (3 s) without a heartbeat; the daemon emulates the DSP far slower than 1500 blocks a second. */
const BLOCKS_PAST_THE_LIMIT = 9000;

/** Wait until the DSP has run `blocks` more frames (1500 a second of emulated time, not wall time). */
async function waitFrames({ session }: PatchedSession, blocks: number): Promise<void> {
  await waitClock(emulatorClock(session), blocks / 1.5);
}
const SITE_VOICE = 1;
const SITE_FX_SEND = 3;
const SITE_RUNNING = 4;
/** `test/dyn-crash`: the mode that faults in an arena block, outside every module's code, and the DSP blocks after its first tick before it does (10 s: the install is done by then). */
const CRASH_OUTSIDE_CODE = 5;
const CRASH_AFTER_BLOCKS = 15_000;
const STAGE_CALL = 4;
const SAFE_DSP = 4;
const SAFE_PANIC = 5;

/** An effect on the send route stops the DSP: the next boot is safe mode, and ABOUT, dk/fault and the log name the module and the site. */
async function expectFxHang(runtime: TestRuntime): Promise<void> {
  const { session, dk } = runtime;
  await expectRuntimeReady(session);
  const plan = await prepareRuntimePlan(session, liveArtifacts(session, 'fault-trace'), [
    'DKRT_HOST_DIR',
    'DKRT_BOOT',
    ...RING_SYMBOLS,
  ]);
  await installWithDebug(runtime, 'test/dyn-fx-hang');
  await waitForSafeMode(runtime);
  await waitForSafeUi(runtime, plan);

  // the card keeps the fault
  const fault = decodeFault(settingsValue(await readSettingsRecord(dk), 'dk/fault') ?? new Uint8Array());
  expect(fault, 'dk/fault is in the settings record').not.toBeNull();
  expect(fault).toMatchObject({
    kind: 'dsp',
    site: SITE_FX_SEND,
    stage: STAGE_CALL,
    step: undefined, // nobody asked for the table before the stop, so the step is not known (finding 257)
    module: 'dyn-fx-hang',
  });

  // safe mode loads no module, so the debug module is not there to answer LOG: the log of the safe boot is the runtime's own ring, which has the
  // finding and the reason, and the record's tail (taken from that ring at the stop) was found
  const log = await expectNoDebugModule(runtime, plan);
  const found = log.filter((e) => e.kind === LOG_KIND.FAULT_FOUND);
  expect(
    found.map((e) => e.args[0]! & 0xff),
    'FAULT_FOUND of kind DSP stopped',
  ).toEqual([2]);
  expect(found[0]!.args[2], 'the module step in the event is not known').toBe(0xffffffff);
  expect(log.filter((e) => e.kind === LOG_KIND.SAFE).map((e) => e.args[0])).toEqual([SAFE_DSP]);
  expect((await readCrashSeen(session, plan)).tail, 'the last events of the boot before').toBeGreaterThan(0);
  expect(
    (await dk.modules()).map((m) => m.name),
    'safe mode loads no module',
  ).toEqual([]);

  await session.expectNoFault('fx hang');
}

/**
 * A send effect that faults in every block: FX_FAULT and FX_DISABLED, tagged with the module's source, and no stop: the row is switched off, the heartbeat goes on,
 * and the watch declares no stop (and the device does not reset) after more than its stall limit of blocks.
 */
async function expectFxFaultEvents(runtime: TestRuntime): Promise<void> {
  const { session, dk } = runtime;
  await expectRuntimeReady(session);
  await installWithDebug(runtime, 'test/dyn-fx-nan');
  const events = await runtime.listen({ fromBoot: true }); // the debug module is loaded; the log is read from the boot, so an event before this call is seen
  await events.until('FX_DISABLED', undefined, { withinMs: 180_000 }); // the guard switched the row off
  const log = await dk.readLog();
  const faults = log.filter((e) => e.kind === LOG_KIND.FX_FAULT);
  const disabled = log.filter((e) => e.kind === LOG_KIND.FX_DISABLED);
  expect(faults.length).toBeGreaterThanOrEqual(1);
  expect(disabled).toHaveLength(1);
  for (const e of [...faults, ...disabled]) {
    expect(e.flags & 1, 'an error event').toBe(1);
    expect((e.flags >> SOURCE_SHIFT) & 0xff, 'the source is the module that owns the row').toBeGreaterThan(0);
    expect(e.args[0], 'the first free effect row').toBe(0);
  }
  expect(faults[faults.length - 1]!.args[1], 'faults counted').toBeGreaterThanOrEqual(8);
  const names = (await dk.modules()).map((m) => m.name);
  expect(names).toContain('test/dyn-fx-nan');
  expect((await dk.info()).safe_mode, 'a faulting effect is no stop').toBe(false);
  expect(log.some((e) => e.kind === LOG_KIND.DSP_STOPPED && (e.flags & 1) !== 0)).toBe(false);
  const boot = log.find((e) => e.kind === LOG_KIND.BOOT_START);
  await waitFrames(runtime, BLOCKS_PAST_THE_LIMIT);
  const later = await dk.readLog();
  expect(later.find((e) => e.kind === LOG_KIND.BOOT_START)?.seq, 'the same boot is still running past the stall limit').toBe(boot?.seq);
  expect(later.filter((e) => e.kind === LOG_KIND.DSP_STOPPED), 'no stop is declared').toEqual([]);
  expect((await dk.info()).safe_mode, 'still no safe mode').toBe(false);
  await session.expectNoFault('fx fault events');
}

/** A panic of the runtime (CMD_FAULT, a failed bounds check) writes a panic record and resets: the next boot is safe mode and dk/fault and the log name it (ABOUT's fault rows are host-tested: `dkrt-sdk` `fault/tests.rs`, `dkrt-menu-list` `about/tests.rs`). */
async function expectRuntimePanic(runtime: TestRuntime): Promise<void> {
  const { session, dk } = runtime;
  await expectRuntimeReady(session);
  const plan = await prepareRuntimePlan(session, liveArtifacts(session, 'fault-trace'), [
    'DKRT_HOST_DIR',
    'DKRT_BOOT',
    ...RING_SYMBOLS,
  ]);
  // the device resets inside the handler and never replies; one try (quick), since a retry would reach the safe boot and panic it too
  await dk.request(CMD.FAULT, Uint8Array.of(1), true).catch(() => undefined);
  await waitForSafeMode(runtime);
  await waitForSafeUi(runtime, plan);

  const fault = decodeFault(settingsValue(await readSettingsRecord(dk), 'dk/fault') ?? new Uint8Array());
  expect(fault, 'dk/fault is in the settings record').not.toBeNull();
  expect(fault).toMatchObject({ kind: 'panic', module: 'runtime', at: 0 });

  const log = await expectNoDebugModule(runtime, plan);
  const found = log.filter((e) => e.kind === LOG_KIND.FAULT_FOUND);
  expect(
    found.map((e) => e.args[0]! & 0xff),
    'FAULT_FOUND of kind panic',
  ).toEqual([3]);
  expect(log.filter((e) => e.kind === LOG_KIND.SAFE).map((e) => e.args[0])).toEqual([SAFE_PANIC]);
  expect((await readCrashSeen(session, plan)).panic, 'the boot found a panic record').toBe(1);

  await session.expectNoFault('runtime panic');
}

/** A module's tick calls into an arena block that holds an illegal instruction, so the PC of the fault is in no module's code (as in a fault in the firmware or the runtime on a module's call): dk/fault and the log name the module as running, not as holding the PC. */
async function expectCrashOutsideCode(runtime: TestRuntime): Promise<void> {
  const { session, dk } = runtime;
  await expectRuntimeReady(session);
  const plan = await prepareRuntimePlan(session, liveArtifacts(session, 'fault-trace'), ['DKRT_BOOT', ...RING_SYMBOLS]);
  // the CPU exception goes to the firmware's vector, as on the device; the daemon keeps this across the resets (the rig sends it with a baseline only)
  await rpc(session, 'cpu.exceptions', { deliver: true });
  await dk.put('cfg/crash-after.bin', Buffer.concat([be32(CRASH_AFTER_BLOCKS), Buffer.from([CRASH_OUTSIDE_CODE])]));
  await installWithDebug(runtime, 'test/dyn-crash');
  // two crashed boots in a row give safe mode, which loads no module: the record of the second crash stays
  await waitForSafeMode(runtime);
  await waitForSafeUi(runtime, plan);

  const fault = decodeFault(settingsValue(await readSettingsRecord(dk), 'dk/fault') ?? new Uint8Array());
  expect(fault, 'dk/fault is in the settings record').toMatchObject({ kind: 'cpu', site: SITE_RUNNING, module: 'dyn-crash' });

  const log = await expectNoDebugModule(runtime, plan);
  expect(
    log.filter((e) => e.kind === LOG_KIND.CRASH_MOD && e.args[0] === 0x100).map((e) => e.args[4]),
    'the record of the boot before says the module was running',
  ).toEqual([SITE_RUNNING]);
}

/** A machine whose render never returns: the DT2 voice site. The machine is put on track 1 through the SRC list (the first run-time machine is the 8th row). */
async function expectVoiceHang(runtime: TestRuntime): Promise<void> {
  const { session, dk } = runtime;
  await expectRuntimeReady(session);
  const plan = await prepareRuntimePlan(session, liveArtifacts(session, 'fault-trace'), ['DKRT_BOOT']);
  await installWithDebug(runtime, 'test/dyn-dsp-hang');
  const events = await runtime.listen({ fromBoot: true });
  // the run-time machine goes on track 1 through the firmware's own kit commit (the chooser UI is not the subject here)
  await setTrackMachine(runtime, 1, 'test/dyn-dsp-hang');
  await events.until('MACHINE_CHANGE', (e) => e.fields.track === 1 && e.fields.new_type !== null && Number(e.fields.new_type) >= 7, { withinMs: 180_000 }); // the run-time machine is on track 1
  await session.client.inputButton(session.key('TRIG 1'), true); // the render hangs on the third block of the note
  await waitForSafeMode(runtime);
  await waitForSafeUi(runtime, plan);

  const fault = decodeFault(settingsValue(await readSettingsRecord(dk), 'dk/fault') ?? new Uint8Array());
  expect(fault).toMatchObject({ kind: 'dsp', site: SITE_VOICE, stage: STAGE_CALL, step: undefined, module: 'dyn-dsp-hang' });
  expect(fault!.id, 'a run-time machine type').toBeGreaterThanOrEqual(7);
  await session.expectNoFault('voice hang');
}

/** The marks around the word the fixture waits on (`_hg_mark`, `_hg_gate`, `_hg_mark2` in test/dyn-dsp-hang), and the L2 range its code and data are placed in. */
const GATE_MARK = Buffer.from([0x54, 0x4c, 0x47, 0x48, 0, 0, 0, 0, 0x55, 0x4c, 0x47, 0x48]);
const L2_FROM = 0x2000_0000;
const L2_TO = 0x200f_a000;
const PEEK_BYTES = 0x1_0000;
/** The DSP's stop is polled this often (blocks) while the emulator is stepped; the release follows the poll that saw the stop. */
const STOP_POLL_BLOCKS = 20;
/** The watch's grace period after a stop (blocks); a unit whose DSP stays stopped past it resets. */
const GRACE_BLOCKS = 1500;
/** Emulated blocks past the end of the grace period that the test keeps watching. */
const MARGIN_BLOCKS = 600;

/** The DSP byte address of the fixture's gate word: the word between the two marks, found by reading the L2 range (it is loaded where the allocator puts it). */
async function findGate(session: PatchedSession['session']): Promise<number> {
  for (let at = L2_FROM; at < L2_TO; at += PEEK_BYTES) {
    const { hex } = await rpc<{ hex: string }>(session, 'dsp.peek', { addr: at, len: Math.min(PEEK_BYTES, L2_TO - at) });
    const found = Buffer.from(hex.replaceAll('??', '00'), 'hex').indexOf(GATE_MARK);
    if (found >= 0) return at + found + 4;
  }
  throw new Error('the gate word of test/dyn-dsp-hang is not in DSP memory');
}

/** The RMS of one WAV capture (two channels of float32, as `pcm.tap` writes it). */
function rmsOf(file: string): number {
  const data = fs.readFileSync(file).subarray(44);
  let sum = 0;
  for (let i = 0; i < data.length; i += 4) sum += data.readFloatLE(i) ** 2;
  return Math.sqrt(sum / Math.max(1, data.length / 4));
}

/**
 * A machine whose render freezes the DSP long enough for the watch to declare a stop, then goes on inside the grace period: the unit does not reset (the
 * watch judges the recovery on the block clock, every pass). The emulator is paused and stepped, so the poll that sees the stop (`DKRT_DSP_STOPPED`) and
 * the release of the DSP (a write of the word it waits on) are a few blocks apart; the blocks of each span are in the failure message.
 */
async function expectVoiceFreezeRecovers(runtime: TestRuntime): Promise<void> {
  const { session, dk } = runtime;
  await expectRuntimeReady(session);
  const plan = await prepareRuntimePlan(session, liveArtifacts(session, 'fault-trace'), ['DKRT_BOOT', 'DKRT_DSP_STOPPED']);
  await installWithDebug(runtime, 'test/dyn-dsp-hang');
  const events = await runtime.listen({ fromBoot: true });
  await setTrackMachine(runtime, 1, 'test/dyn-dsp-hang');
  await events.until('MACHINE_CHANGE', (e) => e.fields.track === 1 && e.fields.new_type !== null && Number(e.fields.new_type) >= 7, { withinMs: 180_000 });
  const gate = await findGate(session);
  const boot = (await dk.readLog()).find((e) => e.kind === LOG_KIND.BOOT_START);
  expect(boot, 'the boot is in the log').toBeDefined();

  // paused: the next steps are the only time that passes
  await rpc(session, 'run.mode', { mode: 'paused' });
  const stoppedAddr = planSymbol(plan, 'DKRT_DSP_STOPPED');
  const pressed = await frames(session);
  await session.client.inputButton(session.key('TRIG 1'), true); // the render freezes on the third block of the note
  let at = pressed;
  while ((await session.client.memPeek(stoppedAddr)) !== 1) {
    at += STOP_POLL_BLOCKS;
    expect(at - pressed, 'the watch declares the stop (4500 blocks without a beat)').toBeLessThan(3 * GRACE_BLOCKS + 3000);
    await runToFrame(session, at);
  }
  const stopSeen = await frames(session);
  await rpc(session, 'dsp.patch', { text: `DM ${gate.toString(16)} 00000001` }); // the DSP leaves its wait
  const released = await frames(session);
  const span = `pressed at block ${pressed}, stop seen at ${stopSeen - pressed} blocks after the press, released ${released - stopSeen} blocks after that`;
  expect(released - stopSeen, `released inside the grace period (${span})`).toBeLessThan(GRACE_BLOCKS / 3);
  await session.client.inputButton(session.key('TRIG 1'), false);
  await rpc(session, 'run.mode', { mode: 'free' });

  // the watch sees the DSP run again: an event with the resumed flag; no hang, no reset
  const resumed = await events.until('DSP_STOPPED', (e) => e.args[4] === 1, { withinMs: 180_000 });
  const resumedAt = await frames(session);
  // keep watching until well past the grace period counted from the stop (the reset would have come 1500 blocks after it)
  await waitFrames(runtime, Math.max(0, stopSeen + GRACE_BLOCKS + MARGIN_BLOCKS - resumedAt));
  const log = await dk.readLog();
  const note = `${span}; resumed event seen ${resumedAt - stopSeen} blocks after the stop, checked ${(await frames(session)) - stopSeen} blocks after it`;
  record(session.runDir, 'freeze-recover-timing', {
    pressed,
    pressToStop: stopSeen - pressed,
    stopToRelease: released - stopSeen,
    stopToResumedSeen: resumedAt - stopSeen,
    stopToCheck: (await frames(session)) - stopSeen,
    resumedArgs: resumed.args,
  });
  expect(resumed.args[4], note).toBe(1);
  expect(log.filter((e) => e.kind === LOG_KIND.DSP_STOPPED && e.args[4] === 1).length, note).toBeGreaterThanOrEqual(1);
  expect(log.filter((e) => e.kind === LOG_KIND.FAULT_FOUND), `no hang record (${note})`).toEqual([]);
  expect(log.filter((e) => e.kind === LOG_KIND.SAFE), `no safe mode (${note})`).toEqual([]);
  expect(log.find((e) => e.kind === LOG_KIND.BOOT_START)?.seq, `the same boot runs (${note})`).toBe(boot!.seq);
  expect(await session.client.memPeek(stoppedAddr), 'dsp_stopped is 0 again').toBe(0);
  expect((await dk.info()).safe_mode, 'no safe mode').toBe(false);

  // the DSP renders again: a new note is not silent
  const file = path.join(session.runDir, 'freeze-recover.wav');
  await rpc(session, 'pcm.tap', { action: 'start' });
  await rpc(session, 'pcm.tap', { action: 'capture', path: file });
  await session.client.inputButton(session.key('TRIG 1'), true);
  await waitFrames(runtime, 300);
  await rpc(session, 'pcm.tap', { action: 'capture_stop' });
  await session.client.inputButton(session.key('TRIG 1'), false);
  expect(rmsOf(file), 'a note after the recovery is not silent').toBeGreaterThan(1e-3);
  await session.expectNoFault('freeze and recover');
}

runtimeTests('an effect that stops the DSP gives safe mode and names the module and the site', expectFxHang, { dsp: 'sharc',
});
// no audio or DSP path
runtimeTests('a crash outside module code names the module as running', expectCrashOutsideCode, { devices: ['dt2'], faults: true });
runtimeTests('effect faults are logged with the module as source and are no stop', expectFxFaultEvents, { dsp: 'sharc' });
// no audio, PCM or DSP path: the panic and the safe boot are ColdFire side only
runtimeTests('a panic of the runtime gives safe mode and names the runtime', expectRuntimePanic);
// the machine module of the test is a Digitakt II port; the CPU crash record of the same file in the dt2 half is crash-capture.device.test.ts
runtimeTests('a machine that stops the DSP gives safe mode and names the module and the voice site', expectVoiceHang, { dsp: 'sharc', devices: ['dt2'] });
runtimeTests('a DSP that freezes and recovers does not reset the unit', expectVoiceFreezeRecovers, { dsp: 'sharc', devices: ['dt2'] });
