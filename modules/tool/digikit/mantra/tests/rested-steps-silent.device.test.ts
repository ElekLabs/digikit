import path from 'node:path';
import { windowRms } from '@digi/signal';
import { hasDsp, pollUntil } from '@digi/test-support';
import { expect, test } from 'vitest';
import { devicesOf, FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { panelLedIndex, portHasAnchor } from '@digi/regression/runtime/device-data.ts';
import { bootInfoLoaded } from '@digi/regression/runtime/guest-mailbox.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { record } from '@digi/regression/runtime/artifacts.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { readPcm } from '@digi/regression/runtime/pcm-files.ts';
import { playBars, programTrack, setPatternLength, setStepList } from '@digi/regression/runtime/sequencer-song.ts';
import { AUDIBLE_RATIO, soundsOver, withinDbOfPeak } from '@digi/regression/runtime/tone-level.ts';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { generatorSteps } from './generator/generator-mask.ts';
import { answer, asking as askingOf, driveTrack, gravityVariant, stepsOf, TRACK } from './mantra-device.ts';

/**
 * The steps that mantra sends decide which trigs sound. Unload restores all trigs.
 * Only audio can show that a step is silent.
 * Track 1 has a trig on each of 12 steps. The pattern length is 12, not the default 16.
 * `test/sine-blip` rings for 80 ms (3840 samples at 48 kHz), so each 125 ms step has its own hit.
 * (`test/sine` rings for 2.0 s on the SHARC, longer than a pass.)
 * The test turns the track on with gravity at density 1 and reads `GetState`.
 * The capture is read in windows of one step (`windowRms`). A window sounds when its level is
 * `soundsOver` the level of a silent capture. An onset is a sounding window after a silent one.
 * Three captures, each from a stop: silence, mantra loaded, mantra unloaded.
 * The control first: with no mantra, every window sounds.
 * The pass 0 steps take effect in the second pass, so the capture starts after two passes.
 * Host tests cover the generators and the pass events.
 */
const SINE = 'test/sine-blip';
const MANTRA = 'digikit/mantra';
const SITE = 'cf.sequencer.site.isr_build_trig_call';
const NOTE = 60;
// 12 steps, not the default 16: the service's `TrackLength` follows the firmware's wrap rule.
const LENGTH = 12;
// A step list of 6 on that track: the pass is 6 steps, but the step counter still runs to 12.
const LIST = 6;
const PASSES = 4;
// One window is one step: 125 ms, 6000 frames at 48 kHz. The capture starts on the step clock's
// wrap (`playBars`, polled every ALIGN_MS), so an 80 ms blip fills one window.
const ALIGN_MS = 5;
// A window sounds within 40 dB of the hit peak: below the 0.016-0.031 hits, above the 1e-5 tail.
const AUDIBLE_DB = 40;
const WINDOW_FRAMES = 6000;
const SILENT_MS = 1000;
const DRAINED = { drained: true } as const;
const GENERATOR = 'gravity';
const DENSITY = 1;
/** The gravity parameter after density, at its declared default (the map: four on the floor). */
const VARIANT = gravityVariant();
/** The steps gravity plays in each pass of `length` steps. All passes must give the same steps. */
const maskAt = (length: number): number[] => {
  const first = generatorSteps(GENERATOR, DENSITY, VARIANT, 1, length);
  for (let pass = 2; pass <= PASSES + 3; pass++) {
    if (generatorSteps(GENERATOR, DENSITY, VARIANT, pass, length).join() !== first.join()) throw new Error(`gravity's mask changes from pass to pass: the expectation counts one mask`);
  }
  // onsets are countable when the hits are 2 or more steps apart
  if (first.length === 0 || first.some((step, at) => at > 0 && step - first[at - 1]! < 2)) throw new Error(`the mask ${first.join()} has hits too close to count as onsets`);
  return first;
};
const MASK_STEPS = maskAt(LENGTH);

/**
 * Reads the windows of a stereo interleaved capture. A window sounds within `AUDIBLE_DB` of the
 * loudest one. An onset is a sounding window after a silent one.
 */
function shape(pcm: Float32Array): { windows: number; quiet: number; loud: number; onsets: number; sounding: number; levels: number[]; pattern: string } {
  const mono = new Float32Array(pcm.length / 2);
  for (let n = 0; n < mono.length; n++) mono[n] = (pcm[2 * n]! + pcm[2 * n + 1]!) / 2;
  const levels = windowRms(mono, WINDOW_FRAMES);
  const peak = Math.max(0, ...levels);
  const sounds = (level: number) => withinDbOfPeak(level, peak, AUDIBLE_DB);
  let quiet = 0;
  let loud = 0;
  let onsets = 0;
  let last: boolean | undefined;
  for (const level of levels) {
    const on = sounds(level);
    if (!on) quiet++;
    else loud++;
    if (on && last === false) onsets++;
    last = on;
  }
  return { windows: levels.length, quiet, loud, onsets, sounding: peak, levels: levels.map((l) => Number(l.toFixed(5))), pattern: levels.map((l) => (sounds(l) ? '#' : '.')).join('') };
}

/** The level of a capture's silence: the largest window RMS of a capture in which nothing plays. */
const silentLevel = (pcm: Float32Array): number => {
  const mono = new Float32Array(pcm.length / 2);
  for (let n = 0; n < mono.length; n++) mono[n] = (pcm[2 * n]! + pcm[2 * n + 1]!) / 2;
  return Math.max(...windowRms(mono, WINDOW_FRAMES));
};

cardRigs('mantra: a published step mask decides which trigs sound', { devices: devicesOf((d) => portHasAnchor(d, FIRMWARE[d], SITE) && hasDsp(d)), dsp: 'sharc', symbols: CARD_SYMBOLS, initial: () => ({}), uploads: true, relaxFs: true }, (h) => {
  const asking = <T>(rt: TestRuntime, use: Parameters<typeof askingOf<T>>[2]): Promise<T> => askingOf(h, rt, use);

  /** Loads the machine and mantra, turns `TRACK` on with gravity and waits until it is active. */
  const startMantra = async (density: number): Promise<TestRuntime> => {
    const rt: TestRuntime = await h.load('mantra', { modules: [SINE, MANTRA], selection: [SINE, MANTRA].map((id) => moduleStorePath(h.device, id)) });
    const loaded = await bootInfoLoaded(rt.session, h.plan, 2);
    expect(loaded.results.slice(0, 2), 'the machine and mantra load').toEqual([0, 0]);

    // Queries go over the USB session. Each call runs emulated time until the answer comes.
    await driveTrack(h, rt, GENERATOR, [density]);

    return rt;
  };

  /** One run: track 1 plays 12 steps; `list` is its step-list count (0 for none). Returns the silent level and the gated and control captures (mantra loaded, then unloaded). */
  const scenario = async (list: number) => {
    const mantra = moduleStorePath(h.device, MANTRA);
    const rt = await startMantra(DENSITY);
    await programTrack(rt, h.device, 1, Array.from({ length: LENGTH }, (_, i) => i + 1), NOTE);
    await setPatternLength(rt, h.device, LENGTH);
    if (list > 0) await setStepList(rt, h.device, 1, list);
    await rpc(rt.session, 'pcm.tap', { action: 'start' });

    // the silent reference: the transport stopped, nothing plays
    const silentFile = path.join(rt.session.runDir, 'silent.wav');
    await rpc(rt.session, 'pcm.tap', { action: 'capture', path: silentFile });
    const t0 = await rt.clock.now();
    await pollUntil(rt.clock, async () => (await rt.clock.now()) - t0, (elapsed) => elapsed >= SILENT_MS, { withinMs: 30_000, intervalMs: 100, message: 'emulated time did not pass for the silent capture' });
    await rpc(rt.session, 'pcm.tap', { action: 'capture_stop' });
    const silent = silentLevel(readPcm(silentFile));

    // The runtime refuses an unload during play (E_RELOAD_PLAYING), so each phase starts from a stop.
    const play = async (tag: string) => {
      await rt.ui.tap('PLAY', { until: DRAINED });
      await playBars(rt, 2, `${tag}: the transport did not play two passes`, ALIGN_MS);
      const file = path.join(rt.session.runDir, `${tag}.wav`);
      await rpc(rt.session, 'pcm.tap', { action: 'capture', path: file });
      await playBars(rt, PASSES, `${tag}: the transport did not play ${PASSES} passes`);
      await rpc(rt.session, 'pcm.tap', { action: 'capture_stop' });
      await rt.ui.tap('STOP', { until: DRAINED });
      await rt.ui.tap('STOP', { until: DRAINED });
      return shape(readPcm(file));
    };

    const gated = await play('gated');
    // The current steps are the generator's steps, and every step from the track's length on.
    const state = answer(await asking(rt, (client) => client.getState({})));
    const heard = state.driven.find((d) => d.track === TRACK);
    expect(heard?.heard, 'GetState: a pass was heard').toBe(true);
    expect(stepsOf(heard!.mask, list > 0 ? LIST : LENGTH), 'GetState: the mask in force is the generator\'s').toEqual(maskAt(list > 0 ? LIST : LENGTH));
    expect(await h.usb(rt, (dk) => dk.unloadAndWait(mantra)), 'mantra unloads while the transport is stopped').toEqual({ result: 0, unloaded: true });
    const control = await play('control');
    record(h.artifacts, list > 0 ? 'rested-steps-list' : 'rested-steps', { silent, gated, control });
    await rt.session.expectNoFault('mantra');
    return { silent, gated, control };
  };

  test('on a track length of 12 set in the pattern (the firmware wraps at it), gravity at density 1 sounds the steps of its mask in each pass of 12, and unloading the module restores all 12', async () => {
    const { silent, gated, control } = await scenario(0);
    const report = JSON.stringify({ silent, gated, control, passes: PASSES, maskSteps: MASK_STEPS, steps: LENGTH, audibleRatio: AUDIBLE_RATIO });
    console.info(`rested-steps ${report}`);
    // The control: with no mantra, all 12 trigs sound in every pass.
    expect(control.quiet, `control, mantra unloaded: no window is silent; ${report}`).toBe(0);
    expect(soundsOver(control.sounding, silent), `control sounds over the silent reference; ${report}`).toBe(true);
    // The pass has LENGTH steps: the capture holds PASSES passes, one more or less at the ends.
    expect(gated.windows, `the windows are PASSES passes of ${LENGTH} steps; ${report}`).toBeGreaterThanOrEqual((PASSES - 1) * LENGTH);
    expect(gated.windows, report).toBeLessThanOrEqual((PASSES + 1) * LENGTH);
    // The hits of the steps are the onsets; the other steps are silent.
    // The capture can start and end inside a pass.
    const hits = MASK_STEPS.length * PASSES;
    expect(gated.onsets, `one onset for each hit of the mask in each pass played (${hits}, a pass more or less at the ends); ${report}`).toBeGreaterThanOrEqual(hits - MASK_STEPS.length);
    expect(gated.onsets, report).toBeLessThanOrEqual(hits + MASK_STEPS.length);
    // Each hit sounds in one window: the blip is shorter than a step.
    expect(gated.loud, `a hit fills one step window; ${report}`).toBeLessThanOrEqual(hits + MASK_STEPS.length);
    expect(gated.quiet, `the rested steps are silent: a silent stretch in each pass; ${report}`).toBeGreaterThanOrEqual(PASSES - 1);
  });

  // Only the firmware shows this: the step counter runs to the track length, 12, and ignores the list.
  // So each 12 steps use steps 6 to 11 while the pass is 6 long.
  // The steps are those for a pass of 6, so the capture has that pattern twice in each 12 steps.
  test('with a step list of 6 on a track of 12, a step past the list follows its position in the pass: the mask of 6 plays in both halves of the 12 steps', async () => {
    const { gated } = await scenario(LIST);
    const mask = maskAt(LIST);
    const report = JSON.stringify({ gated, listMask: mask, list: LIST, steps: LENGTH });
    console.info(`rested-steps-list ${report}`);
    // Each window repeats the window LIST before it, with the hits of the list's steps.
    const windows = gated.pattern.split('').map((c) => c === '#');
    for (let i = LIST; i < windows.length; i++) expect(windows[i], `window ${i} repeats window ${i - LIST}; ${report}`).toBe(windows[i - LIST]);
    const cycles = windows.length / LIST;
    expect(gated.loud, `each pass of ${LIST} sounds the ${mask.length} hits of its mask; ${report}`).toBeGreaterThanOrEqual(Math.floor(cycles) * mask.length);
    expect(gated.loud, report).toBeLessThanOrEqual(Math.ceil(cycles) * mask.length);
  });

  // Only the firmware shows this: the pass count restarts at PLAY and CONTINUE, so each first pass
  // plays the pass 0 steps (docs/findings/196 section 16, 205).
  // Mantra sends them at the claim and after a settings change, also while stopped.
  // The capture starts before PLAY. Window i is step i of the first pass.
  const TRIG_KEYS = Array.from({ length: LENGTH }, (_, i) => i + 1);
  const PLAYS_LED = 0x11;
  const REST_LED = 0x1a;
  const PLAYHEAD_LED = 0x71;
  const ONSET_LEVEL = 0.003;
  test('the first pass after PLAY, after STOP and PLAY and after CONTINUE plays the mask of pass 0, and the trig keys show it while stopped and follow an edit', async () => {
    const rt = await startMantra(DENSITY);
    const pass0 = (density: number) => generatorSteps(GENERATOR, density, VARIANT, 0, LENGTH);
    const first = pass0(DENSITY);
    const edited = pass0(DENSITY + 3);
    expect(first.join(), 'the edit changes the mask of pass 0 (else the keys prove nothing)').not.toBe(edited.join());
    expect(first.length, 'the mask of pass 0 rests steps (else the first pass proves nothing)').toBeLessThan(LENGTH);
    await programTrack(rt, h.device, 1, TRIG_KEYS, NOTE);
    await setPatternLength(rt, h.device, LENGTH);

    // In grid recording, a stopped transport shows the pass 0 steps, also after an edit.
    const hex = async () => (await rt.session.leds()).leds;
    const keyLook = async (): Promise<number[]> => {
      const all = await hex();
      return TRIG_KEYS.map((k) => parseInt(all.slice(2 * panelLedIndex(h.device, `TRIG ${k}`), 2 * panelLedIndex(h.device, `TRIG ${k}`) + 2), 16));
    };
    const showing = (steps: number[]) => async () => (await keyLook()).every((v, i) => v === PLAYHEAD_LED || v === (steps.includes(i) ? PLAYS_LED : REST_LED));
    await rt.ui.tap('RECORD', { until: { state: async () => (await keyLook())[LENGTH - 1]!, done: (v) => v !== 0x01, what: 'the trig keys lit in grid recording' } });
    await pollUntil(rt.clock, showing(first), (ok) => ok, { withinMs: 30_000, intervalMs: 50, message: `the stopped keys did not show the mask of pass 0 (${first.join()})` });
    answer(
      await asking(rt, async (client) => {
        const seen = answer(await client.getTracks({ firstTrack: 0 }));
        return client.setTrack({ track: TRACK, on: true, generator: GENERATOR, values: [DENSITY + 3], revision: seen.tracks.find((t) => t.track === TRACK)!.revision });
      }),
    );
    await pollUntil(rt.clock, showing(edited), (ok) => ok, { withinMs: 30_000, intervalMs: 50, message: `the stopped keys did not follow the edit to ${edited.join()}` });
    answer(
      await asking(rt, async (client) => {
        const seen = answer(await client.getTracks({ firstTrack: 0 }));
        return client.setTrack({ track: TRACK, on: true, generator: GENERATOR, values: [DENSITY], revision: seen.tracks.find((t) => t.track === TRACK)!.revision });
      }),
    );
    await pollUntil(rt.clock, showing(first), (ok) => ok, { withinMs: 30_000, intervalMs: 50, message: 'the stopped keys did not follow the edit back' });

    await rpc(rt.session, 'pcm.tap', { action: 'start' });
    const playLed = async () => parseInt((await hex()).slice(2 * panelLedIndex(h.device, 'PLAY'), 2 * panelLedIndex(h.device, 'PLAY') + 2), 16);
    const settle = async (ms: number) => {
      const t0 = await rt.clock.now();
      await pollUntil(rt.clock, async () => (await rt.clock.now()) - t0, (elapsed) => elapsed >= ms, { withinMs: 30_000, intervalMs: 20, message: 'emulated time did not pass' });
    };
    /**
     * Captures from before PLAY to the end of pass 2, and stops.
     * Returns the steps that sound in the first pass, counted from the first onset.
     */
    const firstPass = async (tag: string): Promise<number[]> => {
      const file = path.join(rt.session.runDir, `${tag}.wav`);
      await rpc(rt.session, 'pcm.tap', { action: 'capture', path: file });
      await rt.ui.tap('PLAY', { until: { state: playLed, done: (v) => v !== 0x01, what: 'PLAY lit' } });
      await playBars(rt, 2, `${tag}: the transport did not play two passes`, ALIGN_MS);
      await rpc(rt.session, 'pcm.tap', { action: 'capture_stop' });
      await rt.ui.tap('STOP', { until: { state: playLed, done: (v) => v === 0x01, what: 'PLAY dark' } });
      await rt.ui.tap('STOP', { until: { state: playLed, done: (v) => v === 0x01, what: 'PLAY dark after the second STOP' } });
      await settle(200);
      const pcm = readPcm(file);
      const mono = new Float32Array(pcm.length / 2);
      for (let n = 0; n < mono.length; n++) mono[n] = (pcm[2 * n]! + pcm[2 * n + 1]!) / 2;
      const onset = mono.findIndex((v) => Math.abs(v) > ONSET_LEVEL);
      expect(onset, `${tag}: the capture holds a hit`).toBeGreaterThanOrEqual(0);
      const levels = windowRms(mono.subarray(Math.max(0, onset - 200)), WINDOW_FRAMES).slice(0, LENGTH);
      const peak = Math.max(...levels);
      const sounding = levels.map((l, i) => (withinDbOfPeak(l, peak, AUDIBLE_DB) ? i : -1)).filter((i) => i >= 0);
      record(h.artifacts, `first-pass-${tag}`, { onset, sounding, levels: levels.map((l) => Number(l.toFixed(5))) });
      return sounding;
    };
    // The first step is a hit, so the onset starts the window grid.
    expect(first[0], 'gravity plays step 0 in pass 0').toBe(0);
    expect(await firstPass('play'), 'the first pass after PLAY plays the mask of pass 0').toEqual(first);
    expect(await firstPass('stop-play'), 'the first pass after STOP, STOP and PLAY').toEqual(first);
    await rt.session.expectNoFault('mantra first pass');
  });
});
