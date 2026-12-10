import { poolOf } from '@digi/dk-session';
import { pollUntil } from '@digi/test-support';
import { commitNameHash } from '@digi/test-support/commit-records';
import { expect } from 'vitest';
import { moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { sendNote, sendNoteOff } from '@digi/regression/runtime/midi.ts';
import type { TestRuntime } from '@digi/regression/test-runtime.ts';
import { RUNTIME_FAILURES } from './assert-load.ts';
import type { RuntimeModule } from './manifests.ts';

/** The phases of a module's life after the load that the machine and fx contract suites share: a live job, the capacity pools it moves, and the health after a note. The surface
 * (what the module registers, which knob it writes) stays in `services/<surface>/tests/contract/case.ts`. */

const NOTE_CHANNEL = 1;
const NOTE = 57;

/** The boot epoch of the daemon: a live job must not change it (no restart). */
export async function epochOf(runtime: TestRuntime): Promise<number> {
  const epoch = (await runtime.session.status()).epoch;
  if (typeof epoch !== 'number') throw new Error('daemon status must report a numeric epoch');
  return epoch;
}

/**
 * One live job (`UNLOAD` or `LOAD` of the module's card file) that must end with result 0 and no restart. A load waits on the firmware's MODULE_COMMIT of the module (the event that
 * says its rows are written), listened for before the job starts.
 */
export async function expectLiveJob(runtime: TestRuntime, op: 'unload' | 'load', module: RuntimeModule, epoch: number): Promise<void> {
  const { dk, session } = runtime;
  const file = moduleStorePath(session.options.device, module.id);
  const events = op === 'load' ? await runtime.listen() : undefined;
  const end = op === 'load' ? await dk.loadAndWait(file) : await dk.unloadAndWait(file);
  expect(end, `${op} of ${module.id}`).toEqual({ result: 0, unloaded: op === 'unload' });
  await events?.until('MODULE_COMMIT', (e) => Number(e.fields.name_hash) === commitNameHash(module.id), { withinMs: 5000 });
  expect(await epochOf(runtime), `${op} of ${module.id} did not restart the firmware`).toBe(epoch);
  expect((await dk.readLog()).filter((e) => RUNTIME_FAILURES.has(e.kind)), `${op} of ${module.id} logged no runtime failure`).toEqual([]);
  await session.expectNoFault(`${op} of ${module.id}`);
}

/** The capacity pools `ids` in use now, by id. A pool whose service has not started yet is not reported: it counts 0 (the first machine's load starts the machines service, so the baseline before it reads 0). */
export async function poolsUsed(runtime: TestRuntime, ids: readonly string[]): Promise<Record<string, number>> {
  const caps = await runtime.dk.capacity();
  return Object.fromEntries(ids.map((id) => [id, poolOf(caps, id)?.used ?? 0]));
}

/** Waits (emulated time) until the pools `ids` satisfy `done`, and returns them: a job's rows reach the pool counts when the firmware commits them, after the job's own end. */
export async function untilPools(
  runtime: TestRuntime,
  ids: readonly string[],
  done: (used: Record<string, number>) => boolean,
  message: string,
): Promise<Record<string, number>> {
  return pollUntil(runtime.clock, () => poolsUsed(runtime, ids), done, { withinMs: 5000, message });
}

/**
 * The process phase under `dsp: 'link'`: a note on the track, then the firmware's health. The linked DSP runs no module code, so this asserts only what the firmware shows: no fault,
 * no runtime failure in the log, the module's fault count 0 and its guard on. Whether the audio is right is the SHARC rig's (`packages/sharc-rig-kit`), not this suite's.
 */
export async function expectHealthyAfterNote(runtime: TestRuntime, module: RuntimeModule): Promise<void> {
  const { dk, session } = runtime;
  await sendNote(runtime, NOTE_CHANNEL, NOTE, 100);
  await runtime.ui.wait({ drained: true });
  await sendNoteOff(runtime, NOTE_CHANNEL, NOTE);
  await runtime.ui.wait({ drained: true });
  const entry = (await dk.modules()).find((m) => m.name === module.id);
  expect(entry, `${module.id} is still loaded after the note`).toBeDefined();
  expect({ faults: entry!.faults, guard_off: entry!.guard_off }, `${module.id} guard after the note`).toEqual({ faults: 0, guard_off: false });
  expect((await dk.readLog()).filter((e) => RUNTIME_FAILURES.has(e.kind)), 'no runtime failure after the note').toEqual([]);
  await session.expectNoFault(`note after loading ${module.id}`);
}
