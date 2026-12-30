import path from 'node:path';
import { type Device, pollUntil, word } from '@digi/test-support';
import { expect, test } from 'vitest';
import { LOG_KIND } from '@digi/dk-session/gen_proto';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { liveArtifacts, record } from '@digi/regression/runtime/artifacts.ts';
import { pickSine } from '@digi/regression/runtime/panel-waits.ts';
import { DEBUG_MODULE } from '@digi/regression/runtime/debug-module.ts';
import { moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { bootInfo } from '@digi/regression/runtime/guest-mailbox.ts';
import { loadCode } from '@digi/regression/runtime/load-states.ts';
import { runtimeTests } from '@digi/regression/runtime/runtime-tests.ts';
import { buildPanelProject, loadPanelProject, PLACEHOLDER_PC, savePanelProject, TRACK_OBJ_WORD, trackType, voiceRows } from '@digi/regression/runtime/project-kit.ts';
import { cardRig } from '@digi/regression/runtime/card-rig.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { FIRMWARE, FULL_TIER, describeOn } from '@digi/regression/runtime/devices.ts';
import { dynType } from '@digi/regression/runtime/machine-type.ts';
import { planSymbol, prepareRuntimePlan, type RuntimePlan } from '@digi/regression/runtime/runtime-plan.ts';
import { cliInstall, transferCommand } from '@digi/regression/runtime/transfer-cli.ts';
import { imagelessBlock } from '@digi/regression/runtime/synth.ts';
import { needPool, poolOf } from '@digi/dk-session';
import { epochOf, moduleRows, popcount, reloadChecked } from './reload-support.ts';

/**
 * The bookkeeping of a reload, a load and an unload on the real firmware: no DSP code runs and no PCM is read, so the file runs on link (the code channel is acknowledged, the DSP part of
 * `test/sine` loads). The sound of a reload (silence inside the swap, the pitch after it) is reload.device.test.ts on the SHARC.
 *
 * - (a) a code-only module (`test/lfo-shape`) reloads: result 0 with the old module torn down, no new boot, no row or placeholder left over, the machine selection view still remembered.
 * - (c) the reload of the machine `test/sine` is refused while the transport plays (`E_RELOAD_PLAYING`, the old module is live and the counter did not move) and goes through after STOP. This
 *   is the one proof that the firmware's transport state reaches the refusal; the order and wording of the refusals are unit tests.
 * - (d) five more reloads of the machine (20 in the full tier): the machine type, its voice row and what the image has in use stay as they were before the first reload.
 * - an absent machine module reads MISSING, and a project that uses a reloaded machine still finds it (below).
 */
const E_RELOAD_PLAYING = loadCode('E_RELOAD_PLAYING');
const RELOADS = FULL_TIER ? 20 : 5;
const CAPACITY_POOLS = ['core.modules', 'machines.types', 'machines.voice_rows', 'machines.param_rows', 'core.dsp_area', 'core.arena'];

async function expectReloadRefusals(rt: TestRuntime): Promise<void> {
  const device = rt.session.options.device as 'dt2' | 'dn2';
  const machinePath = moduleStorePath(device, 'test/sine');
  const shapePath = moduleStorePath(device, 'test/lfo-shape');
  const artifacts = liveArtifacts(rt.session, 'reload-refusals');
  await cliInstall(rt.session, 'test/lfo-shape', artifacts, [DEBUG_MODULE, 'test/sine']);
  const plan = await prepareRuntimePlan(rt.session, artifacts, ['DKRT_BOOT', 'ui_machine_view_info']);
  const epoch = await epochOf(rt);
  const before = await moduleRows(rt);
  record(artifacts, 'modules-before', before);

  const start = await rt.dk.capacity();

  // (a) a code-only module
  await reloadChecked(rt, plan, shapePath, '(a) code-only module', epoch);
  expect((await moduleRows(rt)).map((m) => m.name).toSorted(), '(a) the modules are the same').toEqual(before.map((m) => m.name).toSorted());

  // (c) refused while the transport plays; the old module stays and nothing is counted
  const sine = before.find((m) => m.name === 'test/sine')!;
  await rt.ui.tap('PLAY', { until: { ms: 300, why: 'the transport starts' } });
  const refused = await rt.dk.reloadAndWait(machinePath);
  expect(refused, '(c) the transport plays: refused before the unload').toEqual({ result: E_RELOAD_PLAYING, unloaded: false });
  expect((await moduleRows(rt)).find((m) => m.name === 'test/sine')?.types, '(c) the old module is live').toEqual(sine.types);
  await rt.ui.tap('STOP', { until: { ms: 300, why: 'the transport stops' } });
  await rt.ui.tap('STOP', { until: { ms: 300, why: 'the second STOP resets the transport' } });
  await reloadChecked(rt, plan, machinePath, '(c) after STOP', epoch);

  // (d) more reloads of the machine: a reload that leaks DSP area, arena or a row shows in what the image accounts for, against the state before the first reload
  for (let cycle = 1; cycle <= RELOADS; cycle++) {
    await reloadChecked(rt, plan, machinePath, `(d) reload ${cycle}`, epoch);
    const now = (await moduleRows(rt)).find((m) => m.name === 'test/sine')!;
    expect({ types: now.types, rows: now.rows, faults: now.faults }, `(d) reload ${cycle}: the machine type and the voice row stay, no fault`).toEqual({ types: sine.types, rows: sine.rows, faults: 0 });
    const cap = await rt.dk.capacity();
    for (const id of CAPACITY_POOLS) expect(poolOf(cap, id)?.used, `(d) reload ${cycle}: ${id} in use changed`).toBe(poolOf(start, id)?.used);
  }
}

runtimeTests('RELOAD of a code-only module, and the refusal of a machine while the transport plays', expectReloadRefusals);

// ---- An absent machine module ----
/**
 * An absent machine module reads MISSING and holds the silent placeholder voice row (docs/plans/extension-model.md E5d), on both devices. The machine is `test/sine` (the machine the other live tests use;
 * the plan names the pluck machine, which needs the sample pool: the sine has the same row lifecycle).
 *
 * Before the unload the machine is in the selection list (its row has a list name). `UNLOAD` of the machine with the module outside the saved selection:
 * - the machine row's short name (the text the track label draws) is `MISS`, and the machine is not in the selection list (the row's list name is the empty string);
 * - the machine's voice row is the MISSING placeholder (the registry word `pc` the ColdFire wrote is `PLACEHOLDER_PC`, a row no engine calls), against its own code before the unload: this is what
 *   keeps the type silent, and it fails when the unload left the module's row or a gap row. That the DSP renders silence for such a row is the SHARC proof of `reload.device.test.ts`
 *   and the rig case of the placeholder window, not repeated here;
 * - `LOAD` of it again: the short name is the machine's own, the voice row is the row it had (the same `pc` as before the unload), and the kit's stored knob bytes of track 1 (the sound array, DT2:
 *   `+0x14`, 0x8c bytes of the track object) are the bytes before the unload: the unload and the load wrote nothing to the track.
 *
 * Boot path: the machines service is a provider that loads only when a selected module needs it, so a boot with the debug module alone loads no machines service, reads no
 * sticky map and writes no row. The boot path therefore runs with a second machine module (`test/native-page`) selected beside the debug module: the machines service loads, the
 * number of `test/sine` is still in the map (the map keeps the numbers of modules that are not selected) and no module has it. After the restart, once the loads of the boot are over,
 * the service parks it, so the row's short name reads `MISS` (waited on firmware state) and the log holds no `MACHINE_TYPE_EVICTED` error (no number was left without a row). The
 * silence of that row is the unit test of the service and the rig case (a track cannot hold the type after a restart without a saved project). Then a live load of `test/sine`
 * takes the parked row back and the machine is its own again (a restart before the stable period ends would start a safe boot, so the test does not restart twice).
 *
 * Also replaces `live.device.test.ts` (deleted), in the same boot: its "a plain unload leaves a gap row that plays the first stock machine" assertions, its `wb transfer load` / `unload` events, and the bookkeeping of a live load and unload that only the firmware shows. After every job: the result and `unloaded` flag,
 * no new boot (the epoch), the voice rows in use are the rows the module masks name, no `TABLE_BAD`; for the machine LOADS says UNLOADED then ACTIVE at the index it had, MODULES omits then lists it, the file stays on the card,
 * the machine type and voice row are those of the boot, and the capacity in use is as at the start. A code-only module (`test/c-demo`, no service) is
 * loaded outside the boot selection at a new index, unloaded and loaded again at the same index first.
 *
 *  */
/** Where the kit's stored knob bytes of track 1 can be read (the sound array, finding 02): only the Digitakt II track object is mapped in the tests. */
const KNOB_BYTES: Partial<Record<Device, { at: number; words: number }>> = { dt2: { at: TRACK_OBJ_WORD + 0x14, words: 0x8c / 4 } };
/** A second machine module that keeps the machines service loaded while `test/sine` is not selected. */
const OTHER_ID = 'test/native-page';
/** A module that needs no service and builds no menu (`init` logs one line; no builder call, no menu, no DSP part). */
const SHAPE_ID = 'test/c-demo';

/** The NUL-terminated string at `addr`, read by words. */
async function cstr(rt: TestRuntime, addr: number): Promise<string> {
  const out: number[] = [];
  for (let k = 0; k < 40; k += 4) {
    const w = await word(rt.session, addr + k);
    out.push(w >>> 24, (w >>> 16) & 255, (w >>> 8) & 255, w & 255);
    if (out.includes(0)) break;
  }
  const end = out.indexOf(0);
  return Buffer.from(end < 0 ? out : out.slice(0, end)).toString('latin1');
}

/** Row layout from `rows_info` (words: M_ROWS 3, M_ROW_SIZE 4, M_FIRST 5, O_NAME 18, O_SNAME 19, EMPTY 29): the machine row of `type`. */
const INFO = { rows: 3, size: 4, first: 5, name: 18, sname: 19, empty: 29 } as const;

async function machineRow(rt: TestRuntime, plan: RuntimePlan, type: number) {
  const info = planSymbol(plan, 'rows_info');
  const w = (i: number) => word(rt.session, info + 4 * i);
  const row = (await w(INFO.rows)) + ((await w(INFO.size)) * (type - (await w(INFO.first))));
  return { row, name: await w(INFO.name), sname: await w(INFO.sname), empty: await w(INFO.empty) };
}

/** The short name of the machine row of `type` (the text the page and the track label draw). */
async function shortName(rt: TestRuntime, plan: RuntimePlan, type: number): Promise<string> {
  const r = await machineRow(rt, plan, type);
  return cstr(rt, await word(rt.session, r.row + r.sname));
}

/** The `pc` word of the voice row `mask` names (the machine's one row): a word the ColdFire writes, so the link shadow holds it. */
async function voicePc(rt: TestRuntime, plan: RuntimePlan, mask: number): Promise<number> {
  const row = Math.log2(mask);
  if (!Number.isInteger(row)) throw new Error(`the machine owns one voice row, its mask is ${mask.toString(2)}`);
  const all = await voiceRows(rt.session, plan, row + 1);
  record(liveArtifacts(rt.session, 'missing'), `voice-row-${row}`, all);
  return all[row]![1];
}

/** Whether the machine row of `type` has a list name (the selection list shows it). */
async function listed(rt: TestRuntime, plan: RuntimePlan, type: number): Promise<boolean> {
  const r = await machineRow(rt, plan, type);
  return (await word(rt.session, r.row + r.name)) !== r.empty;
}

const moduleNames = async (rt: TestRuntime) => (await moduleRows(rt)).map((m) => m.name).toSorted();

/** The state of one module in LOADS, by file name. */
const loadsEntry = async (rt: TestRuntime, modulePath: string) => (await rt.dk.loadStates()).find((m) => m.name === modulePath.split('/').at(-1));

/** What every finished job leaves (only the firmware shows it): the job's result and `unloaded` flag, no new boot (the epoch), the voice rows in use are the rows the module masks name (a MISSING placeholder row is no row in use) and no table check failed. */
async function expectJobLeftNothing(rt: TestRuntime, why: string, epoch: number, want: { result: number; unloaded: boolean }): Promise<void> {
  const st = await rt.dk.reloadState();
  expect({ result: st.result, unloaded: st.unloaded }, `${why}: RELOAD_STATE`).toEqual(want);
  expect(await epochOf(rt), `${why}: a boot happened`).toBe(epoch);
  const [cap, mods] = [await rt.dk.capacity(), await moduleRows(rt)];
  const named = mods.reduce((n, m) => n + popcount(m.rows), 0);
  expect(needPool(cap, 'machines.voice_rows').used, `${why}: voice rows in use (the row masks of the modules name ${named}; a placeholder is not counted)`).toBe(named);
  expect((await rt.dk.readLog()).filter((e) => e.kind === LOG_KIND.TABLE_BAD), `${why}: a table check failed`).toEqual([]);
}

/**
 * A code-only module (`test/c-demo`: no service, no menu, no DSP part) on the card and outside the boot selection: `wb transfer load` loads it at a new selection index, LOADS says ACTIVE,
 * MODULES lists it; `unload` takes it down (LOADS says UNLOADED at the same index, its file stays on the card); `load` again gives the same index; the capacity is as it was.
 */
async function expectLiveCodeOnly(rt: TestRuntime, artifacts: string, shapePath: string, epoch: number, start: Awaited<ReturnType<TestRuntime['dk']['capacity']>>): Promise<void> {
  await transferCommand(rt.session, ['install', SHAPE_ID], path.join(artifacts, 'install-shape.log'));
  const before = (await rt.dk.loadStates()).length;
  const names = await moduleNames(rt);
  const events = await transferCommand(rt.session, ['load', shapePath], path.join(artifacts, 'cli-load-shape.log'));
  expect(events.at(-1), '(code-only) wb transfer load: the done event lists the path').toMatchObject({ event: 'done', op: 'load', done: [shapePath] });
  await expectJobLeftNothing(rt, '(code-only) load', epoch, { result: 0, unloaded: false });
  const shape = await loadsEntry(rt, shapePath);
  expect(shape?.state, '(code-only) LOADS says ACTIVE').toBe('ACTIVE');
  expect(shape?.index, '(code-only) the load took a new selection index').toBe(before);
  expect(await moduleNames(rt), '(code-only) MODULES lists it').toEqual([...names, SHAPE_ID].toSorted());

  const gone = await transferCommand(rt.session, ['unload', shapePath], path.join(artifacts, 'cli-unload-shape.log'));
  expect(gone.at(-1), '(code-only) wb transfer unload').toMatchObject({ event: 'done', op: 'unload', done: [shapePath] });
  await expectJobLeftNothing(rt, '(code-only) unload', epoch, { result: 0, unloaded: true });
  expect(await moduleNames(rt), '(code-only) after the unload MODULES does not list it').toEqual(names);
  const unloaded = await loadsEntry(rt, shapePath);
  expect({ state: unloaded?.state, index: unloaded?.index }, '(code-only) LOADS says UNLOADED at the same index').toEqual({ state: 'UNLOADED', index: shape?.index });
  expect((await rt.dk.list()).map((e) => e.path), '(code-only) the file is still on the card').toContain(shapePath);
  expect(await rt.dk.loadAndWait(shapePath), '(code-only) load again').toEqual({ result: 0, unloaded: false });
  await expectJobLeftNothing(rt, '(code-only) load again', epoch, { result: 0, unloaded: false });
  expect(await loadsEntry(rt, shapePath), '(code-only) the same index and ACTIVE again').toMatchObject({ state: 'ACTIVE', index: shape?.index });
  expect(await rt.dk.unloadAndWait(shapePath), '(code-only) unload again').toEqual({ result: 0, unloaded: true });
  await expectJobLeftNothing(rt, '(code-only) unload again', epoch, { result: 0, unloaded: true });
  const end = await rt.dk.capacity();
  // the module is unloaded at the end: its row stays in the small image-less record the runtime keeps for it, which is the one thing in the arena that was not there before
  const kept = (id: string) => (id === 'core.arena' ? imagelessBlock() : 0);
  for (const id of CAPACITY_POOLS) expect(poolOf(end, id)?.used, `(code-only) ${id} in use is as it was before the loads, plus the record that keeps the unloaded module's row`).toBe((poolOf(start, id)?.used ?? 0) + kept(id));
}

async function trackWords(rt: TestRuntime, device: Device): Promise<number[] | undefined> {
  const where = KNOB_BYTES[device];
  if (!where) return undefined;
  return Promise.all(Array.from({ length: where.words }, (_, i) => word(rt.session, where.at + 4 * i)));
}

async function expectMissingAndSilent(rt: TestRuntime): Promise<void> {
  const device = rt.session.options.device;
  const artifacts = liveArtifacts(rt.session, 'missing');
  const sinePath = moduleStorePath(device, 'test/sine');
  await cliInstall(rt.session, 'test/sine', artifacts, [DEBUG_MODULE]);
  const plan = await prepareRuntimePlan(rt.session, artifacts, ['rows_info', 'DKRT_BOOT', 'voices.rows', 'dyndsp_info']);
  // the next boot would load the debug module alone: the machine is outside the saved selection
  await rt.dk.select([moduleStorePath(device, DEBUG_MODULE)]);
  await transferCommand(rt.session, ['install', OTHER_ID], path.join(artifacts, 'install-other.log'));
  const sine = (await rt.dk.modules()).find((m) => m.name === 'test/sine')!;
  const type = sine.types[0]!;
  const epoch = await epochOf(rt);
  const start = await rt.dk.capacity();
  const bootIndex = (await loadsEntry(rt, sinePath))?.index;
  expect(bootIndex, 'the machine has a selection index from the boot').toBeGreaterThanOrEqual(0);
  await expectLiveCodeOnly(rt, artifacts, moduleStorePath(device, SHAPE_ID), epoch, start);
  await pickSine(rt);

  expect(await listed(rt, plan, type), 'the loaded machine is in the selection list').toBe(true);
  const liveRow = await voicePc(rt, plan, sine.rows);
  expect(liveRow, 'the loaded machine has its own voice code, not the placeholder').not.toBe(PLACEHOLDER_PC);
  const ownShort = await shortName(rt, plan, type);
  expect(ownShort, 'the loaded machine has its own short name').not.toBe('MISS');
  const stored = await trackWords(rt, device);

  expect(await rt.dk.unloadAndWait(sinePath), 'the unload').toEqual({ result: 0, unloaded: true });
  expect(await voicePc(rt, plan, sine.rows), 'the absent machine keeps its voice row as the placeholder no engine calls (silence)').toBe(PLACEHOLDER_PC);
  await expectJobLeftNothing(rt, 'unload', epoch, { result: 0, unloaded: true });
  expect(await moduleNames(rt), 'the machine is gone from MODULES').toEqual([]);
  expect(await loadsEntry(rt, sinePath), 'LOADS says UNLOADED at the index it had').toMatchObject({ state: 'UNLOADED', index: bootIndex });
  expect((await rt.dk.list()).map((e) => e.path), 'the file is still on the card').toContain(sinePath);
  expect(await shortName(rt, plan, type), 'the track label of the absent machine').toBe('MISS');
  expect(await listed(rt, plan, type), 'the absent machine is not in the selection list').toBe(false);
  await rt.session.expectNoFault('a note on the absent machine');
  expect((await rt.dk.readLog()).filter((e) => e.kind === LOG_KIND.TABLE_BAD), 'a table check failed').toEqual([]);

  // the load through the CLI (the one device proof of `wb transfer load`)
  const back = await transferCommand(rt.session, ['load', sinePath], path.join(artifacts, 'cli-load.log'));
  expect(back.at(-1), 'wb transfer load: the done event lists the path').toMatchObject({ event: 'done', op: 'load', done: [sinePath] });
  await expectJobLeftNothing(rt, 'load', epoch, { result: 0, unloaded: false });
  const loaded = (await rt.dk.modules()).find((m) => m.name === 'test/sine')!;
  expect(loaded.types, 'the machine type keeps its number (a track that names it plays it again)').toEqual(sine.types);
  expect(loaded.rows, 'the voice row is the one it had').toBe(sine.rows);
  expect(await loadsEntry(rt, sinePath), 'LOADS says ACTIVE at the index it had').toMatchObject({ state: 'ACTIVE', index: bootIndex });
  expect(await shortName(rt, plan, type), 'the machine has its own short name again').toBe(ownShort);
  expect(await voicePc(rt, plan, loaded.rows), 'the voice row runs the machine code it had before the unload').toBe(liveRow);
  const end = await rt.dk.capacity();
  // the code-only module of the part before this one is still unloaded: its record keeps its row, and nothing else is new in the arena
  for (const id of CAPACITY_POOLS) expect(poolOf(end, id)?.used, `${id} in use is as it was before the unload and the load, plus the record of the code-only module's row`).toBe((poolOf(start, id)?.used ?? 0) + (id === 'core.arena' ? imagelessBlock() : 0));
  const after = await trackWords(rt, device);
  if (stored) expect(after, "the kit's stored knob bytes are the bytes before the unload (the load restores the sound only)").toEqual(stored);

  // the boot path: the selection is the debug module alone, the machine's number stays in the sticky map, and the machines service parks it once the boot's loads are over
  const down = await transferCommand(rt.session, ['unload', sinePath], path.join(artifacts, 'cli-unload.log'));
  expect(down.at(-1), 'wb transfer unload: the done event lists the path').toMatchObject({ event: 'done', op: 'unload', done: [sinePath] });
  await rt.dk.select([moduleStorePath(device, DEBUG_MODULE), moduleStorePath(device, OTHER_ID)]);
  await restart(rt, plan);
  const parked = await pollUntil(rt.clock, () => shortName(rt, plan, type), (n) => n === 'MISS', { withinMs: 30_000, message: 'the absent machine reads MISS after the restart' });
  expect(parked).toBe('MISS');
  expect(await listed(rt, plan, type), 'the absent machine is not in the selection list after the restart').toBe(false);
  const errors = (await rt.dk.readLog()).filter((e) => e.kind === LOG_KIND.MACHINE_TYPE_EVICTED);
  expect(errors, 'no number was left without a row (MACHINE_TYPE_EVICTED)').toEqual([]);
  // the placeholder parked at boot gives its row back to a live load of the machine: the row is its own again
  expect(await rt.dk.loadAndWait(sinePath), 'the live load of the machine after the boot').toEqual({ result: 0, unloaded: false });
  expect(await shortName(rt, plan, type), 'the machine is its own again after the load').toBe(ownShort);
  await rt.session.expectNoFault('the boot path of an absent machine');
}

/**
 * `RESTART` once the session is stable, then the wait for the new boot in emulated time. Two boots in a row that end before the stable period (30 s of
 * DSP blocks, `DkrtBootInfo.stable`) start the third in safe mode, which loads no module (runtime/core/src/rs/src/safe_mode.rs `ui_pass`).
 */
async function restart(rt: TestRuntime, plan: RuntimePlan): Promise<void> {
  await pollUntil(rt.clock, async () => (await bootInfo(rt.session, plan)).stable, (v) => v === 1, {
    withinMs: 40_000,
    message: 'the session is stable (the boot counter is back to 0) before the restart',
  });
  await rt.dk.restart();
  await rt.dk.waitForBoot();
}

runtimeTests('an unloaded machine reads MISSING and holds a placeholder voice row, and the load restores the sound only', expectMissingAndSilent);

// ---- A project that uses the machine ----
/** DT2 only: `trackType` reads a Digitakt II track object. */
describeOn('dt2', `DT2 ${FIRMWARE.dt2} reload: a project that uses the reloaded machine`, () => {
  const run = cardRig('dt2', 'reload-project', { dsp: 'link', roots: RT, symbols: CARD_SYMBOLS, initial: () => ({}), project: true, uploads: true, relaxFs: true });

  test('a project saved with the machine finds it again after a reload', async () => {
    const sinePath = moduleStorePath('dt2', 'test/sine');
    const rt = await run.load('project', { modules: ['test/sine'], selection: [sinePath] });
    const type = await dynType(rt.session, run.plan, 'test/sine', 'sine');
    // two parameter values, a trig with a p-lock and a sound lock, built on the panel; the stock project loader resolves the type
    await buildPanelProject(rt, [{ track: 1, type, hint: 7 }]);
    expect(await trackType(rt.session, 1), 'track 1 holds the machine').toBe(type);
    await savePanelProject(rt);
    expect(await run.usb(rt, (dk) => dk.reloadAndWait(sinePath)), 'the reload of the machine').toEqual({ result: 0, unloaded: true });
    await loadPanelProject(rt);
    expect(await trackType(rt.session, 1), 'after the project load track 1 holds the type of the reloaded machine').toBe(type);
    await rt.session.expectNoFault('project round trip of a reloaded machine');
  }, 900_000);
});
