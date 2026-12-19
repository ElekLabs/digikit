import path from 'node:path';
import { windowRms } from '@digi/signal';
import { hasDsp, pollUntil } from '@digi/test-support';
import { createServiceClient, type ServiceClient } from '@digi/module-ui';
import { deviceQueryChannel } from '@digi/workbench-core/module-ui/device-queries.ts';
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
import { generators } from '../workbench/gen/generators.ts';
import { Mantra } from '../workbench/gen/mantra_pb.js';
import { generatorSteps } from './generator-mask.ts';

/**
 * What only the firmware shows: a step mask the module publishes decides which programmed trigs of a track sound, and unloading the module gives them back. Track 1 has a trig on every
 * one of its 12 steps (the track length, set as the pattern length the firmware's wrap rule reads, not the default 16; note C, `test/sine-blip`); the test turns track 1 on with gravity at density 1 through the module's own `SetTrack` query, over the USB session with the client code the Workbench page uses, and reads what the module reports with `GetState`. The premise: a hit sounds for less than one step. A step is 125 ms (a pass is 1.5 s of 12 steps) and `test/sine-blip` rings 80 ms (3840 samples at 48 kHz), so every step's hit is separable and a rested step is a silent window. (`test/sine` itself rings 2.0 s on the SHARC, the whole pass, so one hit would fill every window of a pass and no rest could show.) The capture is read as windows of one step, 125 ms (`windowRms`): a window sounds when its level is `soundsOver` the level
 * of a silent capture (the same test as the sequencer's audio test), and an onset is a sounding window after a silent one. Three captures, each from a stop: the silent reference (nothing
 * plays), the gated play, and the play after mantra unloads. The CONTROL comes first: with mantra not driving, every window of every step sounds. Then the gated play: the steps the
 * generator's mask names sound, one onset each in each pass, and a silent stretch in every pass (the mask is the generator's own, `generatorSteps`, for the settings written to the card).
 * The first mask is published in the first pass and takes effect in the second, so the capture starts after two passes. The generators are host tests of the module, and the claim and the
 * pass event over fake services are its lifecycle host test; what only the audio shows is that a rested step makes no sound.
 */
const SINE = 'test/sine-blip';
const MANTRA = 'digikit/mantra';
const SITE = 'cf.sequencer.site.isr_build_trig_call';
const NOTE = 60;
// the track length: not the default 16, so the pass the module sees (the service's `TrackLength`, which applies the firmware's wrap rule) is 12 steps
const LENGTH = 12;
// a step list of 6 on that track: the pass is 6 steps (the pass counter wraps at the list count) while the step the builder gets still runs to 12
const LIST = 6;
const PASSES = 4;
// one window is one step: 125 ms per step = 6000 frames at 48 kHz; the capture starts on the step clock's wrap (`playBars`, polled every ALIGN_MS), so the windows are the steps and an 80 ms blip fills one
const ALIGN_MS = 5;
// a window sounds when it is within 40 dB of the capture's hit peak: well below the 0.016-0.031 hits, well above the 1e-5 release tail
const AUDIBLE_DB = 40;
const WINDOW_FRAMES = 6000;
const SILENT_MS = 1000;
const DRAINED = { drained: true } as const;
/** The 0-based track the module drives: track 1 of the pattern. */
const TRACK = 0;
const STATE_ASKS = 40;
const GENERATOR = 'gravity';
const DENSITY = 1;
/** The gravity parameter after density, at its declared default (the map: four on the floor). */
const VARIANT = generators.find((g) => g.name === GENERATOR)!.params[1].default;
/** The steps gravity plays at these settings in every pass played of a pass `length` steps long (the mask of a pass is the same for all of them, else the expectation below is wrong). */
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

/** The windows of a capture (stereo, interleaved): which of them sound (within `AUDIBLE_DB` of the capture's loudest window), and the onsets (a sounding window after a silent one). */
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

/** The value of an answer of the module; a failed call fails the test. */
function answer<T>(out: { ok: true; value: T } | { ok: false; error: unknown }): T {
  if (!out.ok) throw new Error(`a Mantra query failed: ${JSON.stringify(out.error)}`);
  return out.value;
}

/** The level of a capture's silence: the largest window RMS of a capture in which nothing plays. */
const silentLevel = (pcm: Float32Array): number => {
  const mono = new Float32Array(pcm.length / 2);
  for (let n = 0; n < mono.length; n++) mono[n] = (pcm[2 * n]! + pcm[2 * n + 1]!) / 2;
  return Math.max(...windowRms(mono, WINDOW_FRAMES));
};

// sharc: every case asserts silence or onsets on the PCM windows of the sequencer's steps
cardRigs('mantra: a published step mask decides which trigs sound', { devices: devicesOf((d) => portHasAnchor(d, FIRMWARE[d], SITE) && hasDsp(d)), dsp: 'sharc', symbols: CARD_SYMBOLS, initial: () => ({}), uploads: true, relaxFs: true }, (h) => {
  /** Runs `use` with the client of the loaded module's queries, the same `createServiceClient` over `deviceQueryChannel` that the Workbench builds for its page (the runtime is paused). */
  const asking = <T>(rt: TestRuntime, use: (mantra: ServiceClient<typeof Mantra>) => Promise<T>): Promise<T> =>
    h.usb(rt, async (dk) => {
      const loaded = (await dk.modules()).find((m) => m.name.includes('mantra') && m.uiInstance !== undefined);
      if (!loaded) throw new Error('mantra is not loaded with a Workbench instance');
      const endpoint = dk.moduleQueries(loaded.index, loaded.uiInstance!, () => true);
      return use(createServiceClient(deviceQueryChannel(async () => endpoint), Mantra));
    });

  /** Loads the machine and mantra, turns `TRACK` on with gravity at `density` through the module's queries and waits until GetState lists it as driven. */
  const startMantra = async (density: number): Promise<TestRuntime> => {
    const rt: TestRuntime = await h.load('mantra', { modules: [SINE, MANTRA], selection: [SINE, MANTRA].map((id) => moduleStorePath(h.device, id)) });
    const loaded = await bootInfoLoaded(rt.session, h.plan, 2);
    expect(loaded.results.slice(0, 2), 'the machine and mantra load').toEqual([0, 0]);

    // the Workbench's way in: the module's queries over the USB session, each call stepping emulated time until the answer is there
    const turnedOn = answer(
      await asking(rt, async (client) => {
        const seen = answer(await client.getTracks({ firstTrack: 0 }));
        return client.setTrack({ track: TRACK, on: true, generator: GENERATOR, values: [density], revision: seen.tracks.find((t) => t.track === TRACK)!.revision });
      }),
    );
    expect(turnedOn, 'SetTrack writes the track').toMatchObject({ changed: false, track: { track: TRACK, on: true, generator: GENERATOR, values: [density, VARIANT] } });
    // the module claims the track in its next UI pass: GetState lists it among the driven tracks (a bounded number of calls, each a step of emulated time)
    let driven = false;
    for (let ask = 0; ask < STATE_ASKS && !driven; ask++) {
      const state = answer(await asking(rt, (client) => client.getState({})));
      driven = state.driven.some((d) => d.track === TRACK);
    }
    expect(driven, 'GetState lists the track as driven').toBe(true);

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

    // the runtime refuses an unload while the transport plays (E_RELOAD_PLAYING): each phase plays from a stop and stops again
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
    // what the module reports of the pass last heard: the mask in force names the generator's own steps (it is the same in every pass) and every step from the track's length
    const state = answer(await asking(rt, (client) => client.getState({})));
    const heard = state.driven.find((d) => d.track === TRACK);
    const stepsOf = (mask: Uint8Array, length: number) => Array.from({ length }, (_, step) => step).filter((step) => ((mask[step >> 3]! >> (step & 7)) & 1) === 1);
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
    // the CONTROL: with mantra not driving, every window sounds over the silent level (all 12 trigs of every pass play)
    expect(control.quiet, `control, mantra unloaded: no window is silent; ${report}`).toBe(0);
    expect(soundsOver(control.sounding, silent), `control sounds over the silent reference; ${report}`).toBe(true);
    // the pass is the track length: the capture holds PASSES passes of LENGTH steps (a pass more or less at the ends), not of 16
    expect(gated.windows, `the windows are PASSES passes of ${LENGTH} steps; ${report}`).toBeGreaterThanOrEqual((PASSES - 1) * LENGTH);
    expect(gated.windows, report).toBeLessThanOrEqual((PASSES + 1) * LENGTH);
    // the gated play: the mask's hits are the onsets, the other steps a silent stretch of each pass
    // the capture starts and ends inside a pass (a poll of emulated time decides where): a pass more or less at either end
    const hits = MASK_STEPS.length * PASSES;
    expect(gated.onsets, `one onset for each hit of the mask in each pass played (${hits}, a pass more or less at the ends); ${report}`).toBeGreaterThanOrEqual(hits - MASK_STEPS.length);
    expect(gated.onsets, report).toBeLessThanOrEqual(hits + MASK_STEPS.length);
    // each hit sounds in one step window (blip < one step, windows aligned to the steps), the rest of the steps are silent windows
    expect(gated.loud, `a hit fills one step window; ${report}`).toBeLessThanOrEqual(hits + MASK_STEPS.length);
    expect(gated.quiet, `the rested steps are silent: a silent stretch in each pass; ${report}`).toBeGreaterThanOrEqual(PASSES - 1);
  });

  // What only the firmware shows: the step the builder gets is the position of the step counter (to the track length, 12), the list is not consulted by it, so the second half of each 12 steps names steps 6 to 11 while the pass is 6 long. The mask is the module's for a pass of 6 (the service's `TrackLength`), and each step plays by its position in the pass: the capture repeats the 6-step mask twice in each 12 steps.
  test('with a step list of 6 on a track of 12, a step past the list follows its position in the pass: the mask of 6 plays in both halves of the 12 steps', async () => {
    const { gated } = await scenario(LIST);
    const mask = maskAt(LIST);
    const report = JSON.stringify({ gated, listMask: mask, list: LIST, steps: LENGTH });
    console.info(`rested-steps-list ${report}`);
    // every window repeats the one LIST windows before it, and a pass of LIST windows holds the hits of the list mask: the steps past the list do not play every step or none
    const windows = gated.pattern.split('').map((c) => c === '#');
    for (let i = LIST; i < windows.length; i++) expect(windows[i], `window ${i} repeats window ${i - LIST}; ${report}`).toBe(windows[i - LIST]);
    const cycles = windows.length / LIST;
    expect(gated.loud, `each pass of ${LIST} sounds the ${mask.length} hits of its mask; ${report}`).toBeGreaterThanOrEqual(Math.floor(cycles) * mask.length);
    expect(gated.loud, report).toBeLessThanOrEqual(Math.ceil(cycles) * mask.length);
  });

  // What only the firmware shows: the pass counter starts over at PLAY and at CONTINUE, so the first pass of every start plays the mask published for pass 0, and the trig keys of a stopped transport show it
  // (docs/findings/196 section 16, 205). The mask of pass 0 is published when mantra claims the track and again when its settings change, with the transport stopped. The captures start before PLAY, and the windows
  // are counted from the first onset: window i is step i of the first pass.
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

    // grid recording: the keys of a stopped transport show the mask of pass 0, and follow an edit made while stopped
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
    /** Captures from before PLAY to the end of the second pass and stops (twice: STOP, STOP); the steps whose windows sound in the first pass, counted from the first onset. */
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
    // the first step of the first pass is a hit of the mask (the onset is the window grid's origin)
    expect(first[0], 'gravity plays step 0 in pass 0').toBe(0);
    expect(await firstPass('play'), 'the first pass after PLAY plays the mask of pass 0').toEqual(first);
    expect(await firstPass('stop-play'), 'the first pass after STOP, STOP and PLAY').toEqual(first);
    await rt.session.expectNoFault('mantra first pass');
  });
});
