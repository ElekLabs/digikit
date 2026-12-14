import fs from 'node:fs';
import path from 'node:path';
import { type Device, pollUntil, waitClock, word } from '@digi/test-support';
import { expect, test } from 'vitest';
import { LOG_KIND } from '@digi/dk-session/gen_proto';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { liveArtifacts, record } from '@digi/regression/runtime/artifacts.ts';
import { captureNote } from '@digi/regression/runtime/note-capture.ts';
import { frames, runFrames } from '@digi/regression/runtime/dsp-state.ts';
import { pickSine } from '@digi/regression/runtime/panel-waits.ts';
import { peakWithin } from '@digi/signal';
import { readFloatWav } from '@digi/regression/runtime/pcm-files.ts';
import { DEBUG_MODULE } from '@digi/regression/runtime/debug-module.ts';
import { moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { loadCode } from '@digi/regression/runtime/load-states.ts';
import { BOOT_RELOADS_AT, bootInfo } from '@digi/regression/runtime/guest-mailbox.ts';
import { packModuleVariant, SINE_OCTAVE_UP } from '@digi/regression/runtime/module-variant.ts';
import { sendCc, sendNote, sendNoteOff } from '@digi/regression/runtime/midi.ts';
import { runtimeTests } from '@digi/regression/runtime/runtime-tests.ts';
import { cardRig } from '@digi/regression/runtime/card-rig.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { FIRMWARE, describeOn } from '@digi/regression/runtime/devices.ts';
import { buildPanelProject, dynType, loadPanelProject, PLACEHOLDER_PC, savePanelProject, TRACK_OBJ_WORD, trackType, voiceRows } from '@digi/regression/runtime/project-kit.ts';
import { planSymbol, prepareRuntimePlan, type RuntimePlan } from '@digi/regression/runtime/runtime-plan.ts';
import { cliInstall, transferCommand } from '@digi/regression/runtime/transfer-cli.ts';
import { imagelessBlock } from '@digi/regression/runtime/synth.ts';
import { needPool, poolOf } from '@digi/dk-session';

/**
 * Reload of a content module (docs/plans/extension-model.md E5): `RELOAD` swaps the code, DSP and keys of a loaded module without a boot.
 *
 * Every reload below is followed by the checks of what only the firmware shows: the reload answers result 0 with the old module torn down; no new boot (the epoch); no row or
 * placeholder is left over (the voice rows in use are those the modules' row masks name: a placeholder row would count in use and be in no mask); and the machine selection view
 * the hook remembered is still there (the `machine_view` entry of core/ui names the variable and the builder, and the variable is not 0: the rebuild of the list at the end of a reload
 * has a view to rebuild). The rebuilt list itself is not read. What the runtime keeps on the host is not read here: the job's steps, state and counters are unit tests
 * (`reload.rs`, `loader`), a service's rows and numbers across a reload are the service contract suite (`dkrt_test_support::contract`, case 12b).
 *
 * - (a) a code-only module (`test/lfo-shape`) reloads.
 * - (b) the machine `test/sine`, with a note held by MIDI over the reload and the PCM captured: the level before the reload is audible, at least 3 windows in a row inside the
 *   swap (queued to the new note; the AMP hold is set to NOTE by CC so a held note does not fade by itself) are below 1% of it (the placeholder row, not a stock sound), a control capture of the same note and span without a reload stays above that threshold over the whole
 *   span (so decay alone cannot make the quiet run), and a new note after the swap is audible again. The peaks per window are in the assertion messages and `pcm-windows.json`.
 *   The machine type keeps its number and its voice row.
 * - (c) the reload is refused while the transport plays (`E_RELOAD_PLAYING`, the old module is live and the counter did not move) and goes through after STOP. This is the one
 *   proof that the firmware's transport state reaches the refusal; the order and wording of the refusals are unit tests.
 * - project (DT2): a project that uses `test/sine` on track 1 (two parameter values, a trig with a p-lock and a sound lock, built on the panel) is saved, the machine is reloaded, the
 *   project is loaded: track 1 holds the machine type again and a note plays the same sound (pitch within 1%, peak within 5%). The stock project loader that resolves the type is the
 *   firmware's; the type number the reload keeps is (b) above.
 * - the pitch soak (docs/plans/extension-model.md E5b item 8): two builds of `test/sine` with the same module id and keys that differ in one constant (`packModuleVariant`: the DSP
 *   phase increment, one octave), put on the card alternately and reloaded with a note held, 5 cycles in the gate and 20 in the full tier (`DIGIKIT_TIER=full`). Each cycle: the
 *   pitch of a new note after the swap is that of the build just loaded (220 Hz or 440 Hz, within 2%), so a reload that kept the old DSP image would fail it; the machine type, its
 *   voice row and the guard's fault count are as they were.
 *
 * Run only with the go of the owner (docs/plans/extension-model.md, "Device proof").
 */
/** The store paths (`modules/<kind>/<author>-<name>.dkm`), set at the start of each test. */
let MODULE_PATH = '';
let SHAPE_PATH = '';
const setPaths = (rt: TestRuntime): void => {
  const device = rt.session.options.device as 'dt2' | 'dn2';
  MODULE_PATH = moduleStorePath(device, 'test/sine');
  SHAPE_PATH = moduleStorePath(device, 'test/lfo-shape');
};
const E_RELOAD_PLAYING = loadCode('E_RELOAD_PLAYING');
const SOAK_CYCLES = process.env.DIGIKIT_TIER === 'full' ? 20 : 5;
/** Byte offsets in DkrtBootInfo (runtime/core/abi.toml) and in the `machine_view` entry of core/ui (word 0: the view variable, word 1: the builder). */
const VIEW_INFO_VAR = 0;
const VIEW_INFO_BUILD = 4;
const MIDI_CHANNEL = 1;
/**
 * The AMP envelope CCs of the track (MIDI appendix of each manual: Digitakt II B.5, Digitone II C.5): HOLD and DECAY. HOLD = 127 is NOTE: the hold phase lasts as long as the key
 * is held (the default hold ends by itself and the note faded out in the middle of the measured span), the decay then only shapes the release after the note off.
 */
const AMP_CC = { dt2: { hold: 80, decay: 81 }, dn2: { hold: 85, decay: 86 } } as const;
/**
 * The track's FX send CCs (Digitakt II B.7, Digitone II C.7): delay, reverb, chorus. They are set to 0 so that the capture holds the voice only: the default Digitone II sound sends
 * to the effects, and their tail after the voice is cut (a decorrelated 220 Hz at about -30 dB, left and right unlike) is no leak of the placeholder.
 */
const SEND_CC = { dt2: [84, 85, 12], dn2: [30, 31, 29] } as const;
const NOTE = 57;

const moduleRows = async (rt: TestRuntime) => (await rt.dk.modules()).filter((m) => m.name !== DEBUG_MODULE);
const popcount = (n: number) => n.toString(2).replaceAll('0', '').length;

const epochOf = async (rt: TestRuntime): Promise<number> => {
  const e = (await rt.session.status()).epoch;
  if (typeof e !== 'number') throw new Error('daemon status must report a numeric epoch');
  return e;
};

/** What every reload leaves: see the header. */
async function expectReloadLeftNothing(rt: TestRuntime, plan: RuntimePlan, why: string, epoch: number): Promise<void> {
  expect(await epochOf(rt), `${why}: a boot happened`).toBe(epoch);
  const [cap, mods] = [await rt.dk.capacity(), await moduleRows(rt)];
  const named = mods.reduce((n, m) => n + popcount(m.rows), 0);
  expect(needPool(cap, 'machines.voice_rows')?.used, `${why}: voice rows in use (the row masks of the modules name ${named}; a placeholder row would be one more)`).toBe(named);
  // the runtime's table checks ran over the real firmware tables (host tests run them over fakes only)
  expect((await rt.dk.readLog()).filter((e) => e.kind === LOG_KIND.TABLE_BAD), `${why}: a table check failed`).toEqual([]);
  const info = planSymbol(plan, 'ui_machine_view_info');
  const viewVar = await word(rt.session, info + VIEW_INFO_VAR);
  expect(viewVar, `${why}: the machine_view entry of core/ui names the variable that holds the machine selection view`).not.toBe(0);
  expect(await word(rt.session, info + VIEW_INFO_BUILD), `${why}: the machine_view entry names the list builder`).not.toBe(0);
  expect(await word(rt.session, viewVar), `${why}: the hook remembered the machine selection view`).not.toBe(0);
}

/** One reload of `modulePath`, then the checks of `expectReloadLeftNothing`. */
async function reloadChecked(rt: TestRuntime, plan: RuntimePlan, modulePath: string, why: string, epoch: number): Promise<void> {
  const end = await rt.dk.reloadAndWait(modulePath);
  expect(end, `${why}: the reload of ${modulePath}`).toEqual({ result: 0, unloaded: true });
  await expectReloadLeftNothing(rt, plan, why, epoch);
}

/** Blocks (1500 a second) each capture records: the note, the reload (a few hundred blocks) and the note after it fit with room to spare; `expect` below checks it. */
const CAPTURE_BLOCKS = 8000;
/** Blocks after the swap that the level of the new note is read over. */
const POST_BLOCKS = 300;

async function expectReloadLive(rt: TestRuntime): Promise<void> {
  setPaths(rt);
  const artifacts = liveArtifacts(rt.session, 'reload-live');
  await cliInstall(rt.session, 'test/lfo-shape', artifacts, [DEBUG_MODULE, 'test/sine']);
  const plan = await prepareRuntimePlan(rt.session, artifacts, ['DKRT_BOOT', 'ui_machine_view_info']);
  const epoch = await epochOf(rt);
  const before = await moduleRows(rt);
  record(artifacts, 'modules-before', before);

  // (a) a code-only module
  await reloadChecked(rt, plan, SHAPE_PATH, '(a) code-only module', epoch);
  expect((await moduleRows(rt)).map((m) => m.name).sort(), '(a) the modules are the same').toEqual(before.map((m) => m.name).sort());

  // (b) the machine with DSP, a note held over the reload, PCM captured
  const sine = before.find((m) => m.name === 'test/sine')!;
  await pickSine(rt);
  const amp = AMP_CC[rt.session.options.device as 'dt2' | 'dn2'];
  await sendCc(rt, MIDI_CHANNEL, amp.hold, 127); // the note sounds as long as the key is held: the same in the capture with the reload and in the control
  await sendCc(rt, MIDI_CHANNEL, amp.decay, 64);
  for (const cc of SEND_CC[rt.session.options.device as 'dt2' | 'dn2']) await sendCc(rt, MIDI_CHANNEL, cc, 0); // the voice only: no effect tail in the swap
  const length = CAPTURE_BLOCKS;
  const WINDOWS = 32;
  /** Peaks of `WINDOWS` equal windows of blocks `a..b` of a recording of `length` blocks; a window past the recording throws. */
  const windowsOf = (pcm: Float32Array, a: number, b: number): number[] => {
    const perBlock = pcm.length / length;
    const step = Math.floor((b - a) / WINDOWS);
    if (step < 1) throw new Error(`the span ${a}..${b} is too short for ${WINDOWS} windows`);
    const peaks: number[] = [];
    for (let f = a; f + step <= b; f += step) peaks.push(peakWithin(pcm, Math.floor(f * perBlock), Math.ceil((f + step) * perBlock)));
    return peaks;
  };
  const before0 = await frames(rt.session);
  const trigger = before0 + 300;
  const file = path.join(artifacts, 'swap.wav');
  const mark: { start: number; end: number } = { start: 0, end: 0 };
  await captureNote(rt.session, {
    file,
    trigger,
    tag: 'reload swap',
    length,
    noPress: true,
    during: async () => {
      await sendNote(rt, MIDI_CHANNEL, NOTE, 100);
      await waitClock(rt.clock, 400); // the note sounds for 400 emulated ms before the reload starts
      mark.start = (await frames(rt.session)) - trigger;
      const end = await rt.dk.reloadAndWait(MODULE_PATH);
      mark.end = (await frames(rt.session)) - trigger;
      expect(end, '(b) the reload of the machine').toEqual({ result: 0, unloaded: true });
      await expectReloadLeftNothing(rt, plan, '(b) machine with a note held', epoch);
      // the held note belonged to the old module: a new note after the swap is the proof that the new row plays
      await sendNoteOff(rt, MIDI_CHANNEL, NOTE);
      await sendNote(rt, MIDI_CHANNEL, NOTE, 100);
    },
  });
  const pcm = readFloatWav(file);
  const perBlock = pcm.length / length;
  expect(perBlock, `(b) samples per block of the recording (${pcm.length} samples for ${length} blocks)`).toBeGreaterThan(32);
  expect(mark.start, '(b) the reload started after the note began').toBeGreaterThan(100);
  expect(mark.end + 100 + POST_BLOCKS, `(b) the recording (${length} blocks) must hold the whole swap (${mark.start}..${mark.end}) and ${POST_BLOCKS} blocks of the new note after it`).toBeLessThanOrEqual(length);
  const peak = (a: number, b: number) => peakWithin(pcm, Math.floor(a * perBlock), Math.ceil(b * perBlock));
  const pre = peak(mark.start - 100, mark.start);
  const swap = windowsOf(pcm, mark.start, mark.end);
  const post = peak(mark.end + 100, mark.end + 100 + POST_BLOCKS);
  expect(pre, `(b) the held note is audible before the reload (peak ${pre.toFixed(4)})`).toBeGreaterThan(0.01);
  // a contiguous run of quiet windows inside the swap (queued .. new note), not one dip: at least 3 windows in a row below 1% of the level before
  const quiet = swap.map((p) => p < pre * 0.01);
  let run = 0;
  let best = 0;
  for (const q of quiet) {
    run = q ? run + 1 : 0;
    best = Math.max(best, run);
  }
  // the control: the same note and length, held for the same span, no reload. Its level over the span stays above the threshold, so decay alone cannot make a quiet stretch
  const controlFile = path.join(artifacts, 'control.wav');
  const span = mark.end - mark.start;
  const controlTrigger = (await frames(rt.session)) + 300;
  await captureNote(rt.session, {
    file: controlFile,
    trigger: controlTrigger,
    tag: 'reload control',
    length,
    noPress: true,
    during: async () => {
      await sendNoteOff(rt, MIDI_CHANNEL, NOTE);
      await sendNote(rt, MIDI_CHANNEL, NOTE, 100);
      await waitClock(rt.clock, 400);
      await runFrames(rt.session, span);
    },
  });
  const controlPcm = readFloatWav(controlFile);
  const control = windowsOf(controlPcm, mark.start, mark.end);
  const controlPre = peakWithin(controlPcm, Math.floor((mark.start - 100) * perBlock), Math.floor(mark.start * perBlock));
  record(artifacts, 'pcm-windows', { start: mark.start, end: mark.end, pre, swap, post, control, controlPre });
  expect(best, `(b) a run of at least 3 quiet windows inside the swap: peaks per window ${swap.map((p) => p.toFixed(4)).join(' ')} against ${pre.toFixed(4)} before`).toBeGreaterThanOrEqual(3);
  expect(Math.min(...control), `(b) the control without a reload stays audible over the same span: peaks ${control.map((p) => p.toFixed(4)).join(' ')} against ${controlPre.toFixed(4)}`).toBeGreaterThan(controlPre * 0.01);
  expect(post, `(b) the new module plays again (peak ${post.toFixed(4)} after, ${pre.toFixed(4)} before)`).toBeGreaterThan(pre * 0.1);
  const again = (await moduleRows(rt)).find((m) => m.name === 'test/sine')!;
  record(artifacts, 'sine-after', again);
  expect(again.types, '(b) the machine type keeps its number').toEqual(sine.types);
  expect(again.rows, '(b) the voice row is the one it had (the placeholder row is taken over)').toBe(sine.rows);

  // (c) refused while the transport plays; the old module stays and nothing is counted
  await rt.ui.tap('PLAY', { until: { ms: 300, why: 'the transport starts' } });
  const refused = await rt.dk.reloadAndWait(MODULE_PATH);
  expect(refused, '(c) the transport plays: refused before the unload').toEqual({ result: E_RELOAD_PLAYING, unloaded: false });
  expect((await moduleRows(rt)).find((m) => m.name === 'test/sine')?.types, '(c) the old module is live').toEqual(sine.types);
  await rt.ui.tap('STOP', { until: { ms: 300, why: 'the transport stops' } });
  await rt.ui.tap('STOP', { until: { ms: 300, why: 'the second STOP resets the transport' } });
  await reloadChecked(rt, plan, MODULE_PATH, '(c) after STOP', epoch);
}

/** Upward zero crossings of the left channel (every second sample of the interleaved stereo PCM) of `xs[from..to)`: the frequency between the first and the last. */
function leftHz(xs: Float32Array, from: number, to: number, rate = 48_000): number {
  const at: number[] = [];
  let prev = xs[from]!;
  for (let i = from + 2; i < to; i += 2) {
    if (prev < 0 && xs[i]! >= 0) at.push((i - from) / 2);
    prev = xs[i]!;
  }
  if (at.length < 3) throw new Error(`fewer than two periods in ${(to - from) / 2} samples`);
  return (rate * (at.length - 1)) / (at.at(-1)! - at[0]!);
}

async function expectReloadPitchSoak(rt: TestRuntime): Promise<void> {
  const artifacts = liveArtifacts(rt.session, 'reload-pitch-soak');
  const device = rt.session.options.device as 'dt2' | 'dn2';
  const build = (name: string, edits: Parameters<typeof packModuleVariant>[0]['edits']) =>
    packModuleVariant({ moduleDir: 'tests/fixtures/modules/sine', id: 'test/sine', device, edits, out: path.join(artifacts, `${name}.dkm`) });
  // both builds go through the same pack, so the only difference is the constant
  const builds = [fs.readFileSync(await build('sine-base', [])), fs.readFileSync(await build('sine-octave', [SINE_OCTAVE_UP]))];
  await cliInstall(rt.session, 'test/sine', artifacts, [DEBUG_MODULE]);
  const plan = await prepareRuntimePlan(rt.session, artifacts, ['DKRT_BOOT', 'ui_machine_view_info']);
  const epoch = await epochOf(rt);
  const sine = (await moduleRows(rt)).find((m) => m.name === 'test/sine')!;
  // what the image accounts for: a reload that leaks DSP area, arena or a row per cycle shows here only (the contract suite runs over a fake core)
  const start = await rt.dk.capacity();
  await pickSine(rt);
  const amp = AMP_CC[device];
  await sendCc(rt, MIDI_CHANNEL, amp.hold, 127);
  await sendCc(rt, MIDI_CHANNEL, amp.decay, 64);
  for (const cc of SEND_CC[device]) await sendCc(rt, MIDI_CHANNEL, cc, 0);
  const length = CAPTURE_BLOCKS;
  const hzOf = [220, 440]; // NOTE 57 = A3, then an octave up
  const seen: number[] = [];
  for (let cycle = 0; cycle < SOAK_CYCLES; cycle++) {
    // the card holds the build of this cycle; the build that runs is the other one (the first cycle: the packed fixture, which is the base build)
    const which = (cycle + 1) % 2; // 1 (octave) first, then 0 (base), ...
    await rt.dk.put(MODULE_PATH, builds[which]!);
    const file = path.join(artifacts, `cycle-${cycle}.wav`);
    const trigger = (await frames(rt.session)) + 300;
    const mark = { end: 0 };
    await captureNote(rt.session, {
      file,
      trigger,
      tag: `pitch soak ${cycle}`,
      length,
      noPress: true,
      during: async () => {
        await sendNote(rt, MIDI_CHANNEL, NOTE, 100);
        await waitClock(rt.clock, 400);
        const end = await rt.dk.reloadAndWait(MODULE_PATH);
        mark.end = (await frames(rt.session)) - trigger;
        expect(end, `soak cycle ${cycle}: the reload`).toEqual({ result: 0, unloaded: true });
        await sendNoteOff(rt, MIDI_CHANNEL, NOTE);
        await sendNote(rt, MIDI_CHANNEL, NOTE, 100);
      },
    });
    const pcm = readFloatWav(file);
    const perBlock = pcm.length / length;
    const from = Math.floor((mark.end + 150) * perBlock);
    const to = Math.floor((mark.end + 150 + 400) * perBlock);
    expect(to, `soak cycle ${cycle}: the recording holds the note after the swap (swap ended at block ${mark.end} of ${length})`).toBeLessThanOrEqual(pcm.length);
    const hz = leftHz(pcm, from - (from % 2), to);
    seen.push(hz);
    expect(Math.abs(hz / hzOf[which]! - 1), `soak cycle ${cycle}: the pitch after the swap is ${hz.toFixed(1)} Hz, the build just loaded plays ${hzOf[which]} Hz`).toBeLessThan(0.02);
    const m = (await moduleRows(rt)).find((x) => x.name === 'test/sine')!;
    expect(m.types, `cycle ${cycle}: the machine type moved`).toEqual(sine.types);
    expect(m.rows, `cycle ${cycle}: the voice row moved`).toBe(sine.rows);
    expect(m.faults, `cycle ${cycle}: the guard counted a fault`).toBe(0);
    await expectReloadLeftNothing(rt, plan, `soak cycle ${cycle}`, epoch);
    const cap = await rt.dk.capacity();
    for (const id of ['core.modules', 'machines.types', 'machines.voice_rows', 'machines.param_rows', 'core.dsp_area', 'core.arena'])
      expect(poolOf(cap, id)?.used, `soak cycle ${cycle}: ${id} in use changed`).toBe(poolOf(start, id)?.used);
  }
  record(artifacts, 'pitch-soak', { cycles: SOAK_CYCLES, hz: seen, capacity: await rt.dk.capacity() });
}

runtimeTests('RELOAD swaps a code-only module and a machine without a boot, and refuses while the transport plays', expectReloadLive, { dsp: 'sharc' });
runtimeTests('RELOAD between two builds of a machine that differ in one constant plays the pitch of the build just loaded, cycle after cycle', expectReloadPitchSoak, { dsp: 'sharc' });

const PROJECT_BLOCKS = 4000;
/** The project case is DT2 only (`trackType` reads a Digitakt II track object); the file's other tests run on both devices. */
const PROJECT_DEVICE = 'dt2';

describeOn(PROJECT_DEVICE, `DT2 ${FIRMWARE.dt2} reload: a project that uses the reloaded machine`, () => {
  const run = cardRig('dt2', 'reload-project', {
    dsp: 'sharc',
    roots: RT,
    symbols: CARD_SYMBOLS,
    initial: () => ({}),
    project: true,
    uploads: true,
    relaxFs: true,
  });

  /** A note held 600 emulated ms with the PCM captured: the pitch (left channel) and the peak over blocks 250 .. 700 after the trigger. */
  async function noteOf(rt: TestRuntime, artifacts: string, tag: string): Promise<{ hz: number; peak: number }> {
    const file = path.join(artifacts, `${tag}.wav`);
    const trigger = (await frames(rt.session)) + 300;
    await captureNote(rt.session, {
      file,
      trigger,
      tag,
      length: PROJECT_BLOCKS,
      noPress: true,
      during: async () => {
        await sendNote(rt, MIDI_CHANNEL, NOTE, 100);
        await waitClock(rt.clock, 600);
        await sendNoteOff(rt, MIDI_CHANNEL, NOTE);
      },
    });
    const pcm = readFloatWav(file);
    const perBlock = pcm.length / PROJECT_BLOCKS;
    const from = Math.floor(250 * perBlock) & ~1;
    const to = Math.floor(700 * perBlock);
    return { hz: leftHz(pcm, from, to), peak: peakWithin(pcm, from, to) };
  }

  test('save a project with the machine, reload the machine, load the project: the same sound', async () => {
    const path0 = moduleStorePath('dt2', 'test/sine');
    const rt = await run.load('project', { modules: ['test/sine'], selection: [path0] });
    const artifacts = liveArtifacts(rt.session, 'reload-project');
    const type = await dynType(rt.session, run.plan, 'test/sine', 'sine');
    await buildPanelProject(rt, [{ track: 1, type, hint: 7 }]);
    expect(await trackType(rt.session, 1), 'track 1 holds the machine').toBe(type);
    await savePanelProject(rt);
    // the capture holds the machine alone: AMP HOLD is NOTE, the stock FX sends are 0
    await sendCc(rt, MIDI_CHANNEL, AMP_CC.dt2.hold, 127);
    await sendCc(rt, MIDI_CHANNEL, AMP_CC.dt2.decay, 64);
    for (const cc of SEND_CC.dt2) await sendCc(rt, MIDI_CHANNEL, cc, 0);
    const before = await noteOf(rt, artifacts, 'before');
    expect(before.peak, `the machine is audible (peak ${before.peak.toFixed(4)})`).toBeGreaterThan(0.01);

    // BootSummary.reloads moves when a live job finished; it tells this job's end from the state an earlier job left
    const reloads = planSymbol(run.plan, 'DKRT_BOOT') + BOOT_RELOADS_AT;
    const reloads0 = await word(rt.session, reloads);
    await run.usb(rt, (dk) => dk.reload(path0));
    const end = await pollUntil(rt.clock, async () => ({ st: await run.usb(rt, (dk) => dk.reloadState()), n: await word(rt.session, reloads) }), (v) => v.st.phase === 2 && v.n > reloads0, { withinMs: 20_000, message: 'the reload of the machine finished' });
    expect({ result: end.st.result, unloaded: end.st.unloaded }, 'the reload of the machine').toEqual({ result: 0, unloaded: true });
    await loadPanelProject(rt);
    expect(await trackType(rt.session, 1), 'after the project load track 1 holds the type of the reloaded machine').toBe(type);
    const after = await noteOf(rt, artifacts, 'after');
    record(artifacts, 'project-roundtrip', { before, after });
    expect(Math.abs(after.hz / before.hz - 1), `the pitch after the reload and the project load (${after.hz.toFixed(2)} Hz) is the pitch before (${before.hz.toFixed(2)} Hz)`).toBeLessThan(0.01);
    expect(Math.abs(after.peak / before.peak - 1), `the level after (${after.peak.toFixed(4)}) is the level before (${before.peak.toFixed(4)})`).toBeLessThan(0.05);
    await rt.session.expectNoFault('project round trip of a reloaded machine');
  }, 900_000);
});

// ---- An absent machine module (was missing-machine.device.test.ts; the silence of its placeholder row is case (b) above) ----
/**
 * An absent machine module reads MISSING and holds the silent placeholder voice row (docs/plans/extension-model.md E5d), on both devices. The machine is `test/sine` (the machine the other live tests use;
 * the plan names the pluck machine, which needs the sample pool: the sine has the same row lifecycle).
 *
 * Before the unload the machine is in the selection list (its row has a list name). `UNLOAD` of the machine with the module outside the saved selection:
 * - the machine row's short name (the text the track label draws) is `MISS`, and the machine is not in the selection list (the row's list name is the empty string);
 * - the machine's voice row is the MISSING placeholder (the registry word `pc` the ColdFire wrote is `PLACEHOLDER_PC`, a row no engine calls), against its own code before the unload: this is what
 *   keeps the type silent, and it fails when the unload left the module's row or a gap row. That the DSP renders silence for such a row is the SHARC proof of `reload.device.test.ts` (b)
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

const moduleNames = async (rt: TestRuntime) => (await moduleRows(rt)).map((m) => m.name).sort();

/** The state of one module in LOADS, by file name. */
const loadsEntry = async (rt: TestRuntime, modulePath: string) => (await rt.dk.loadStates()).find((m) => m.name === modulePath.split('/').at(-1));

/** What every finished job leaves (only the firmware shows it): the job's result and `unloaded` flag, no new boot (the epoch), the voice rows in use are the rows the module masks name (a MISSING placeholder row is no row in use) and no table check failed. */
async function expectJobLeftNothing(rt: TestRuntime, why: string, epoch: number, want: { result: number; unloaded: boolean }): Promise<void> {
  const st = await rt.dk.reloadState();
  expect({ result: st.result, unloaded: st.unloaded }, `${why}: RELOAD_STATE`).toEqual(want);
  expect(await epochOf(rt), `${why}: a boot happened`).toBe(epoch);
  const [cap, mods] = [await rt.dk.capacity(), await moduleRows(rt)];
  const named = mods.reduce((n, m) => n + popcount(m.rows), 0);
  expect(needPool(cap, 'machines.voice_rows')?.used, `${why}: voice rows in use (the row masks of the modules name ${named}; a placeholder is not counted)`).toBe(named);
  expect((await rt.dk.readLog()).filter((e) => e.kind === LOG_KIND.TABLE_BAD), `${why}: a table check failed`).toEqual([]);
}

const CAPACITY_POOLS = ['core.modules', 'machines.types', 'machines.voice_rows', 'machines.param_rows', 'core.dsp_area', 'core.arena'];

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
  expect(await moduleNames(rt), '(code-only) MODULES lists it').toEqual([...names, SHAPE_ID].sort());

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
  const device = rt.session.options.device as Device;
  const artifacts = liveArtifacts(rt.session, 'missing');
  const sinePath = moduleStorePath(device as 'dt2' | 'dn2', 'test/sine');
  await cliInstall(rt.session, 'test/sine', artifacts, [DEBUG_MODULE]);
  const plan = await prepareRuntimePlan(rt.session, artifacts, ['rows_info', 'DKRT_BOOT', 'voices.rows', 'dyndsp_info']);
  // the next boot would load the debug module alone: the machine is outside the saved selection
  await rt.dk.select([moduleStorePath(device as 'dt2' | 'dn2', DEBUG_MODULE)]);
  await transferCommand(rt.session, ['install', OTHER_ID], path.join(artifacts, 'install-other.log'));
  const sine = (await rt.dk.modules()).find((m) => m.name === 'test/sine')!;
  const type = sine.types[0]!;
  const epoch = await epochOf(rt);
  const start = await rt.dk.capacity();
  const bootIndex = (await loadsEntry(rt, sinePath))?.index;
  expect(bootIndex, 'the machine has a selection index from the boot').toBeGreaterThanOrEqual(0);
  await expectLiveCodeOnly(rt, artifacts, moduleStorePath(device as 'dt2' | 'dn2', SHAPE_ID), epoch, start);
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
  await rt.dk.select([moduleStorePath(device as 'dt2' | 'dn2', DEBUG_MODULE), moduleStorePath(device as 'dt2' | 'dn2', OTHER_ID)]);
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
