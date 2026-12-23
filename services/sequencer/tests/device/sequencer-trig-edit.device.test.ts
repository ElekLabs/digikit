import { pollUntil, word } from '@digi/test-support';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { expect, test } from 'vitest';
import { devicesOf, FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { panelLedIndex, portAnchorAddress, portHasAnchor } from '@digi/regression/runtime/device-data.ts';
import { bootInfo } from '@digi/regression/runtime/guest-mailbox.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { record } from '@digi/regression/runtime/artifacts.ts';
import { armTrace, readTrace } from '@digi/regression/runtime/pc-trace.ts';
import { loadPanelProject, savePanelProject } from '@digi/regression/runtime/project-menus.ts';
import { playBars } from '@digi/regression/runtime/sequencer-song.ts';
import { guestByte, hasTrig, isMuted, patternFlags } from '@digi/regression/runtime/pattern-flags.ts';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  firmware:
    "the firmware's own per-step setters called from the UI task through the service: the trigs reach the pattern the tick reads, the mute and the clear as the finding says, the key LEDs, the saved project and an edit while playing; the owner's rules, the masks and the steps that change are unit tests of the crate and of the file",
  devices: ['dt2', 'dn2', 'st'],
  dsp: 'zero',
  modules: ['test/sequencer-trig-edit', 'core/services/sequencer'],
});

/**
 * What only the firmware shows about the trig edit of the sequencer service (finding 213, docs/plans/sequencer-change.md 12.10): the firmware's own setters, called from the UI task through the service, put
 * the trigs in the pattern the tick reads, mute and clear as the finding says, the key LEDs show them, a project saved and loaded keeps them, and an edit made again calls no setter. The fixture
 * `test/sequencer-trig-edit` makes the edit in the UI task on a request (SysEx 0x0c) and reports it (0x0d); the owner's rules, the masks and the steps that change are unit tests of the crate and of the file.
 * The pattern data is read from the guest: the record the tick reads for a track starts at `pattern_ptr + track * track_record_size`, and the flag word of a step is the u16 at `2 * step`
 * (bit 0 the trig; 0x7801 with none of 0x780 is the muted trig of the firmware's mute setter). Waits end on the fixture's `done` flag (the request was served in the UI task), on the LED asked for, on the
 * panel's pattern pointer changing and on the step counter's wrap.
 */
const SET_TRIG = 'cf.pattern.fn.set_trig';
const MUTE_TRIG = 'cf.pattern.fn.mute_trig';
const PATTERN_PTR = 'cf.sequencer.value.pattern_ptr';
const RECORD_SIZE = 'cf.sequencer.value.track_record_size';
const FIXTURE = 'test/sequencer-trig-edit';
/** The steps of the longest track where it is not 128 (a Syntakt track has 64). */
const MAX_STEPS: Partial<Record<string, number>> = { st: 64 };
/** Devices whose device file has no `[ui] current_slot_byte`, which the project menu helpers read: the save and load is not driven there. */
const NO_SAVE_FLOW = new Set(['st']);
const WITHIN = { withinMs: 60_000, intervalMs: 20 } as const;
const OFF = 0x01;
const PLAYS = 0x11;
/** The look of a muted trig on the key (finding 205 section 1; the firmware's value, not the service's). */
const MUTED_KEY: Partial<Record<string, number>> = { dt2: 0x41, dn2: 0x41 };

/** The three masks of an edit (bit `s % 8` of byte `s / 8`). */
const mask = (steps: number[]): Buffer => {
  const bytes = Buffer.alloc(16);
  for (const s of steps) bytes[s >> 3]! |= 1 << (s & 7);
  return bytes;
};
const stepsOf = (bytes: Buffer): number[] => Array.from({ length: 128 }, (_, s) => s).filter((s) => (bytes[s >> 3]! >> (s & 7)) & 1);

interface Served {
  done: boolean;
  claim: number;
  edit: number;
  read: number;
  trigs: number[];
  muted: number[];
  ticks: number;
  hz: number;
}

cardRigs('sequencer: the trig edit', { devices: devicesOf((d) => portHasAnchor(d, FIRMWARE[d], SET_TRIG)), dsp: 'zero', symbols: CARD_SYMBOLS, initial: () => ({}), uploads: true, relaxFs: true }, (h) => {
  const at = (name: string) => portAnchorAddress(h.device, FIRMWARE[h.device], name);

  /** Ask the fixture for `op` on `track` ('e' edit, 'r' read) and wait until the UI task served it. */
  async function serve(rt: TestRuntime, op: 'e' | 'r', track: number, edit: { set?: number[]; clear?: number[]; mute?: number[] } = {}): Promise<Served> {
    const body = Buffer.concat([Buffer.from([op.charCodeAt(0), track]), ...(op === 'e' ? [mask(edit.set ?? []), mask(edit.clear ?? []), mask(edit.mute ?? [])] : [])]);
    return h.usb(rt, async (dk) => {
    const sent = await dk.request(0x0c, body);
    expect(sent.status, 'the request is stored').toBe(0);
    const read = async (): Promise<Served> => {
      const b = Buffer.from((await dk.request(0x0d, Buffer.alloc(0))).body);
      return { done: b[0] === 1, claim: b.readInt32BE(1), edit: b.readInt32BE(5), read: b.readInt32BE(9), trigs: stepsOf(b.subarray(13, 29)), muted: stepsOf(b.subarray(29, 45)), ticks: b.readUInt32BE(45), hz: b.readUInt32BE(49) };
    };
    return pollUntil(rt.clock, read, (r) => r.done, { ...WITHIN, message: 'the fixture did not serve the request in the UI task' });
    });
  }

  /** The setters' probes read the return address and the three arguments (track object, step, on or mute) at the entry. */
  const setterProbes = () => [{ pc: at(SET_TRIG), label: 'set', stack: 4 }, { pc: at(MUTE_TRIG), label: 'mute', stack: 4 }];
  /**
   * The calls the service made, each as `step:on`. A call is its arguments, not the hits of the probe: a task switch at the entry of a setter makes the guest run that instruction again on the way back, so the probe counts one call twice
   * (seen on the Syntakt: the first hit has no hit on the next instruction, 70k instructions pass, the second hit has the same stack and arguments). The service calls once per step (host test of the edit); the same step is never called twice with the same value.
   */
  async function setterCalls(rt: TestRuntime): Promise<Record<'set' | 'mute', string[]>> {
    const { hits } = await readTrace(rt.session, { allowTruncated: true });
    const of = (label: string) => [...new Set(hits.filter((x) => x.label === label).map((x) => `${x.stack[2]}:${x.stack[3]}`))];
    return { set: of('set'), mute: of('mute') };
  }

  const byteAt = guestByte;
  /** The flag words of steps 0 to 63 of `track` in the pattern the tick reads (the first 128 bytes of its record). */
  const flags = (rt: TestRuntime, track: number, pattern?: number, steps = 64): Promise<number[]> => patternFlags(rt, h.device, track, pattern, steps);
  const trig = hasTrig;
  const muted = isMuted;

  test('the edit sets, mutes and clears through the firmware setters in the pattern the tick reads; the keys show it, a save and a load keep it, and the same edit again calls no setter', async () => {
    const rt: TestRuntime = await h.load('sequencer-trig-edit', { modules: [FIXTURE], selection: [moduleStorePath(h.device, FIXTURE)] });
    expect((await bootInfo(rt.session, h.plan)).results.slice(0, 1), 'the fixture loads').toEqual([0]);
    await rt.session.expectNoFault('after the fixture loaded');
    console.info('trig-edit stage: loaded');
    const led = (name: string) => panelLedIndex(h.device, name);
    const ledValue = async (index: number): Promise<number> => parseInt((await rt.session.leds()).leds.slice(2 * index, 2 * index + 2), 16);
    const key = (k: number) => ledValue(led(`TRIG ${k}`));

    // grid recording: trigs on steps 0 and 4 by the panel; the track they land in is the selected one
    const before = Array.from({ length: 12 }, () => [] as number[]);
    for (let t = 0; t < 12; t++) before[t] = await flags(rt, t);
    await rt.ui.tap('RECORD', { until: { state: () => ledValue(led('RECORD')), done: (v) => v !== OFF, what: 'RECORD lit' } });
    await rt.ui.tap('TRIG 1', { until: { state: () => key(1), done: (v) => v === PLAYS, what: 'TRIG 1 lit' } });
    await rt.ui.tap('TRIG 5', { until: { state: () => key(5), done: (v) => v === PLAYS, what: 'TRIG 5 lit' } });
    await rt.session.expectNoFault('after the panel trigs');
    console.info('trig-edit stage: panel trigs placed');
    let track = -1;
    for (let t = 0; t < 12; t++) {
      const now = await flags(rt, t);
      if (!trig(before[t]![0]!) && trig(now[0]!) && !trig(before[t]![4]!) && trig(now[4]!)) track = t;
    }
    expect(track, 'the panel trigs are on one track').toBeGreaterThanOrEqual(0);
    await rt.session.expectNoFault('after the track search');
    console.info('trig-edit stage: track found');
    const hand = await flags(rt, track);

    await armTrace(rt.session, { taskPtr: 0, keep: 400, probes: setterProbes() });
    await rt.session.expectNoFault('after arming the probes');
    console.info('trig-edit stage: probes armed');
    const edit = { set: [8], clear: [0], mute: [4] };
    // the fixture serves a request in its pass callback, which runs in the UI task as the module while the transport plays
    await rt.ui.tap('PLAY', { until: { state: () => ledValue(led('PLAY')), done: (v) => v !== OFF, what: 'PLAY lit' } });
    const read = await serve(rt, 'r', track);
    console.info(`trig-edit read ${JSON.stringify(read)}`);
    await rt.session.expectNoFault('after the read request');
    // a device's default pattern can hold trigs of its own (the Syntakt's): the service reads those the flag words show, below the track's length
    const handSteps = hand.flatMap((w, i) => (trig(w) ? [i] : []));
    expect(read.trigs, 'the service reads the panel trigs').toEqual(expect.arrayContaining([0, 4]));
    expect(read.trigs.every((i) => handSteps.includes(i)), 'and no trig that is not there').toBe(true);
    expect(read.muted, 'none muted').toEqual([]);
    let first: Served;
    try {
      first = await serve(rt, 'e', track, edit);
    } catch (e) {
      const t = await readTrace(rt.session, { allowTruncated: true }).catch((x) => String(x));
      console.info(`trig-edit fault: ${String(e)} trace ${JSON.stringify(t)}`);
      throw e;
    }
    expect([first.edit, first.read], 'edited, read').toEqual([0, 0]);
    expect(first.trigs, 'the service reads the trigs it made').toEqual([...read.trigs.filter((i) => i !== 0), 8].toSorted((a, b) => a - b));
    expect(first.muted, 'and the muted one').toEqual([4]);
    const after = await flags(rt, track);
    expect(trig(after[8]!), 'step 8 has a trig').toBe(true);
    expect(muted(after[8]!), 'a new trig is not muted').toBe(false);
    expect(after[8]! & 0x380, 'a new trig takes the track defaults, as a panel trig does').toBe(hand[0]! & 0x380);
    expect(muted(after[4]!), 'step 4 is muted').toBe(true);
    expect(trig(after[0]!), 'step 0 has no trig').toBe(false);
    expect(await setterCalls(rt), 'a set and a clear through the trig setter, a mute through the mute setter').toEqual({ set: ['0:0', '8:1'], mute: ['4:1'] });
    console.info(`trig-edit first ${JSON.stringify(first)}`);
    record(h.artifacts, 'sequencer-trig-edit', { device: h.device, track, ticks: first.ticks, hz: first.hz, flags: { hand: [hand[0], hand[4]], after: [after[0], after[4], after[8]] } });

    // the keys, read with the transport stopped (the playhead would cover a key): the new trig plays, the cleared step is dark, and the muted trig shows the stock look of a muted trig. The value of that look was read on the
    // Digitakt II and Digitone II (finding 205 section 1); the Syntakt's palette differs, so its value is recorded and only has to differ from a plain trig and from dark.
    await rt.ui.tap('STOP', { until: { state: () => ledValue(led('PLAY')), done: (v) => v === OFF, what: 'PLAY dark' } });
    const shown = await pollUntil(rt.clock, async () => [await key(1), await key(5), await key(9)], (v) => v[0] === OFF && v[2] === PLAYS && v[1] !== PLAYS && v[1] !== OFF, { ...WITHIN, message: 'the keys did not show the edit' });
    record(h.artifacts, 'sequencer-trig-edit-keys', { device: h.device, cleared: shown[0], muted: shown[1], new: shown[2] });
    const lookOfMuted = MUTED_KEY[h.device];
    expect(lookOfMuted === undefined || shown[1] === lookOfMuted, 'the muted trig shows the stock look').toBe(true);
    await rt.ui.tap('PLAY', { until: { state: () => ledValue(led('PLAY')), done: (v) => v !== OFF, what: 'PLAY lit' } });

    // the same edit again: no change, and no setter is called
    await armTrace(rt.session, { taskPtr: 0, keep: 400, probes: setterProbes() });
    expect((await serve(rt, 'e', track, edit)).edit).toBe(0);
    expect(await setterCalls(rt), 'no setter call for steps that do not change').toEqual({ set: [], mute: [] });
    expect(await flags(rt, track), 'nothing changed').toEqual(after);

    // a project saved and loaded keeps the edit: the saved form follows the setters' mirror update. The live data is wrecked between the save and the load.
    const saveWreckLoad = async (): Promise<number[] | undefined> => {
      if (NO_SAVE_FLOW.has(h.device)) {
        record(h.artifacts, 'sequencer-trig-edit-save', { device: h.device, driven: false, why: "the project menu helper needs the device file's current slot byte, which this device lacks" });
        return undefined;
      }
      await rt.ui.tap('STOP', { until: { state: () => ledValue(led('PLAY')), done: (v) => v === OFF, what: 'PLAY dark' } });
      await savePanelProject(rt);
      const base = (await word(rt.session, at(PATTERN_PTR))) + track * at(RECORD_SIZE);
      await rpc(rt.session, 'mem.cf.write', { addr: base + 2 * 8, hex: '0000' });
      await rpc(rt.session, 'mem.cf.write', { addr: base + 2 * 2, hex: '0381' });
      await loadPanelProject(rt);
      return flags(rt, track);
    };
    const reloaded = await saveWreckLoad();
    expect(reloaded ?? after, 'the saved edit is back, the wreck is gone').toEqual(after);
    // while the transport plays: the same kinds of edit on other steps (PLAY toggles: only press it when the save and load stopped the transport)
    if ((await ledValue(led('PLAY'))) === OFF) await rt.ui.tap('PLAY', { until: { state: () => ledValue(led('PLAY')), done: (v) => v !== OFF, what: 'PLAY lit' } });
    const live = await serve(rt, 'e', track, { set: [12], mute: [8], clear: [4] });
    expect(live.edit, 'an edit while playing').toBe(0);
    const playing = await flags(rt, track);
    expect([trig(playing[12]!), muted(playing[8]!), trig(playing[4]!)]).toEqual([true, true, false]);
    // a set on a muted trig unmutes it: the firmware's set clears the four override bits and, the trig bit being on already, frees and resets nothing
    const unmuted = await serve(rt, 'e', track, { set: [8] });
    expect([unmuted.edit, unmuted.trigs.includes(8), unmuted.muted.includes(8)], 'a set on a muted trig: made, still a trig, not muted').toEqual([0, true, false]);
    const back = await flags(rt, track);
    expect([trig(back[8]!), muted(back[8]!), back[8]! & 0x7800], 'the override bits are off').toEqual([true, false, 0]);
    await playBars(rt, 1);
    await rt.session.expectNoFault('the edit while playing');
  });

  test('the cost of an edit by step count, and 128 mutes finish with the pattern as asked', async () => {
    const rt: TestRuntime = await h.load('sequencer-trig-edit-cost', { modules: [FIXTURE], selection: [moduleStorePath(h.device, FIXTURE)] });
    expect((await bootInfo(rt.session, h.plan)).results.slice(0, 1), 'the fixture loads').toEqual([0]);
    const led = (name: string) => panelLedIndex(h.device, name);
    const ledValue = async (index: number): Promise<number> => parseInt((await rt.session.leds()).leds.slice(2 * index, 2 * index + 2), 16);
    const pattern = await word(rt.session, at(PATTERN_PTR));
    // the length the track plays: the track's own word when the pattern mode byte is not 0 (the Syntakt's default), else the pattern's word
    const track = 1;
    const own = (await byteAt(rt, pattern + at('cf.sequencer.value.pattern_mode_offset'))) !== 0;
    const lengthAt = own ? pattern + track * at(RECORD_SIZE) + at('cf.sequencer.value.track_length_offset') : pattern + at('cf.sequencer.value.pattern_length_offset');
    const lengthWas = (await byteAt(rt, lengthAt)) * 256 + (await byteAt(rt, lengthAt + 1));
    const longest = MAX_STEPS[h.device] ?? 128;
    const all = Array.from({ length: longest }, (_, s) => s);
    await rt.ui.tap('PLAY', { until: { state: () => ledValue(led('PLAY')), done: (v) => v !== OFF, what: 'PLAY lit' } });
    try {
      const ms = (r: Served) => (r.hz ? (r.ticks * 1000) / r.hz : 0);
      const timings: Record<string, number> = {};
      // the pattern is 16 steps long: a pass of any track is short, and the fixture serves a request at each. Then the pattern's length word is made 128 for the long edits (one pass is then 8 bars).
      for (const n of [1, 16]) {
        const first = all.slice(0, n);
        for (const [op, name] of [['set', 'set'], ['mute', 'mute'], ['clear', 'clear']] as const) {
          const r = await serve(rt, 'e', track, { [op]: first });
          expect(r.edit, `${name} ${n}`).toBe(0);
          timings[`${name} ${n}`] = ms(r);
        }
      }
      await rpc(rt.session, 'mem.cf.write', { addr: lengthAt, hex: longest.toString(16).padStart(4, '0') });
      for (const [op, name] of [['set', 'set'], ['mute', 'mute']] as const) {
        const r = await serve(rt, 'e', track, { [op]: all });
        expect(r.edit, `${name} ${longest}`).toBe(0);
        timings[`${name} ${longest}`] = ms(r);
      }
      // 128 mutes: every trig is muted at the end, none lost
      const state = await serve(rt, 'r', track);
      expect(state.trigs.length, 'every step has its trig').toBe(longest);
      expect(state.muted.length, 'and every trig is muted: no mute was lost').toBe(longest);
      const words = await flags(rt, track, undefined, longest);
      expect(words.every(muted), 'the pattern data says the same').toBe(true);
      const cleared = await serve(rt, 'e', track, { clear: all });
      timings[`clear ${longest}`] = ms(cleared);
      await rt.session.expectNoFault('128 mutes');
      console.info(`trig-edit timings ms ${h.device} ${JSON.stringify(timings)}`);
      record(h.artifacts, 'sequencer-trig-edit-cost', { device: h.device, timings });
    } finally {
      await rpc(rt.session, 'mem.cf.write', { addr: lengthAt, hex: lengthWas.toString(16).padStart(4, '0') });
    }
  });

  test('an edit lands in the pattern the track plays, after boot, after a pattern change', async () => {
    const rt: TestRuntime = await h.load('sequencer-trig-edit-pattern', { modules: [FIXTURE], selection: [moduleStorePath(h.device, FIXTURE)] });
    expect((await bootInfo(rt.session, h.plan)).results.slice(0, 1), 'the fixture loads').toEqual([0]);
    const led = (name: string) => panelLedIndex(h.device, name);
    const ledValue = async (index: number): Promise<number> => parseInt((await rt.session.leds()).leds.slice(2 * index, 2 * index + 2), 16);
    const track = 1;
    let ptn = -1;
    try {
      ptn = led('PTN');
    } catch {
      // no PTN key on this device's panel
    }
    if (ptn < 0) {
      record(h.artifacts, 'sequencer-trig-edit-pattern', { device: h.device, driven: false, why: 'the panel has no PTN key' });
      return;
    }
    const flagByte = at('cf.sequencer.value.pattern_track_flag') + track;
    const signedAt = async (addr: number): Promise<number> => ((await byteAt(rt, addr)) << 24) >> 24;
    const previousPtr = at('cf.sequencer.value.previous_pattern_ptr');
    /** The record the tick reads for the track: the previous pattern while its flag byte is positive, else the live one (finding 196 section 15). */
    const inUse = async (): Promise<number> => ((await signedAt(flagByte)) > 0 ? word(rt.session, previousPtr) : word(rt.session, at(PATTERN_PTR)));
    const records = async (): Promise<number[]> => [...new Set([await word(rt.session, at(PATTERN_PTR)), await word(rt.session, previousPtr)].filter((p) => p !== 0))];
    const trigAt = async (pattern: number, step: number): Promise<boolean> => trig((await flags(rt, track, pattern, 16))[step]!);
    const snapshot = async () => Promise.all((await records()).map(async (p) => [p, await flags(rt, track, p, 16)] as const));
    /** An edit made while the tick reads `playing`: where it lands is checked in every record the tick can read, not only that one. */
    const attempt = async (what: string, STEP: number, op: { set?: number[]; clear?: number[] }, expected: number) => {
      const playing = await inUse();
      const before = await snapshot();
      const r = await serve(rt, 'e', track, op);
      const after = await snapshot();
      const changed = after.filter(([p, w]) => JSON.stringify(w) !== JSON.stringify(before.find(([q]) => q === p)?.[1])).map(([p]) => p);
      record(h.artifacts, `sequencer-trig-edit-pattern-${what}`, { device: h.device, result: r.edit, playing, changed });
      console.info(`trig-edit pattern ${h.device} ${what}: result ${r.edit}, the tick reads ${playing.toString(16)}, records changed ${JSON.stringify(changed.map((p) => p.toString(16)))}`);
      expect(r.edit, `${what}: the result`).toBe(expected);
      // applied: the record the tick reads has the trig and is the only one that changed; refused: nothing changed
      expect({ trigInUse: await trigAt(playing, STEP), changed }, `${what}: where the edit landed`).toEqual(expected === 0 ? { trigInUse: true, changed: [playing] } : { trigInUse: await trigAt(playing, STEP), changed: [] });
    };
    await rt.ui.tap('PLAY', { until: { state: () => ledValue(led('PLAY')), done: (v) => v !== OFF, what: 'PLAY lit' } });
    await attempt('boot', 14, { set: [14] }, 0);
    // another pattern: PTN then a trig key, the switch queued at the end of the pattern. An edit made while it is queued lands in the record the tick reads then (the selected pattern and that record agree: finding 213 section 10).
    await rt.ui.tap('PTN', { until: { state: () => ledValue(led('PTN')), done: (v) => v !== OFF, what: 'PTN lit' } });
    await rt.ui.tap('TRIG 2', { until: { state: () => ledValue(led('TRIG 2')), done: (v) => v !== OFF, what: 'TRIG 2 lit' } });
    await playBars(rt, 2);
    await attempt('changed', 12, { set: [12] }, 0);
    // The refusal (the Track object of the selected pattern is not the record the tick reads) cannot be made here: the fixture serves a request only while the transport plays, the tick rewrites the previous pointer and the flag byte
    // at every step, and a switch leaves the selected pattern and the live record the same. The comparison is a unit test (`pattern_trigs::same_record`), the refusal of the verb another (`not_writable`).
    await rt.session.expectNoFault('edits around a pattern change');
  });
});
