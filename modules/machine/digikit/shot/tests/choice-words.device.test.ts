import fs from 'node:fs';
import { emuMidiSink, trackSetup, withViewObserver } from '@digi/dk-session';
import { deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { describeOn, FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { moduleArtifact, moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { runtimeRig } from '@digi/regression/device/runtime-rig.ts';
import { machineHash } from '@digi/regression/runtime/machine-hash.ts';
import { knobIndex, landOnPage, soundWord, viewWatch } from '@digi/regression/runtime/machine-list.ts';
import { dynamicRange } from '@digi/regression/runtime/synth.ts';
import { expectRuntimeBoot } from '@digi/regression/runtime-boot.ts';
import { grid, placeOf } from '@digi/regression/runtime/glyph-screen.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { MS, encoder, resolveInputs, scheduledTurns } from '@digi/test-support';
import { afterAll, expect, test } from 'vitest';
import { FINE_GLIDE, blockGlide, glideDifferences, valueDifferences, type Glide } from './choice-glide.ts';
import { playOffered } from './play-offered.ts';
import { storeSampleCard } from './store-sample-card.ts';
import { NOTE_SECONDS, tapMode, toneWav } from './wave-playhead.ts';

// A choice of a machine of ours (PLAY is a list, SMP a sample slot) reaches the voice whole: the firmware smooths every knob word once a block, which would play the values
// between two choices for a time. Only the firmware shows the words its frame builder sends. A track with a stock machine keeps the firmware's smoothing, bit for bit.

const shot = 'digikit/shot';
/** 32 frames at 48 kHz at 132000 instructions a millisecond. */
const BLOCK = 88_000;
const [FWD, FWD_LOOP] = [3, 7];
const SMP_TO = 3;
const STOCK_TRACK = 2;
const LOCK_TRACK = 3;
const LFO_SPEED_CC = 102;
/** The largest stored word of the stock track's knobs that the Digitakt II turns, by knob position: the play mode (3) and the length (120). */
const STOCK_KNOB_MAX: Partial<Record<number, number>> = { 1: 3 << 8, 5: 120 << 8 };

type Device = 'dt2' | 'dn2' | 'st';
type Rt = ReturnType<ReturnType<typeof runtimeRig>['fresh']>['runtime'];
type Events = Awaited<ReturnType<Rt['listen']>>;

/**
 * The firmware's smoothed copy of the tracks' knob words and the raw copy that it smooths (finding 04, "The smoother"): where track 1 begins in each, the bytes of a
 * track and the bytes before its words.
 */
const ROWS: Record<Device, { smoothed: number; raw: number; row: number; header: number }> = {
  dt2: { smoothed: 0x80005b50, raw: 0x80003340, row: 0x8e, header: 0x22 },
  dn2: { smoothed: 0x800068e4, raw: 0x80003af0, row: 0xca, header: 0x22 },
  st: { smoothed: 0x80006348, raw: 0x800021b0, row: 0x8e, header: 0x1c },
};
/** Reads a block where the words are followed by the values that they take in turn. */
const FINE = 20;

const hex = (values: number[]) => {
  const runs: [string, number][] = [];
  for (const v of values) {
    const k = v.toString(16);
    if (runs.at(-1)?.[0] === k) runs.at(-1)![1]++;
    else runs.push([k, 1]);
  }
  return runs.map(([k, n]) => `${k}x${n}`).join(' ');
};

function rigFor(device: Device, name: string, withShot: boolean) {
  let dir: string | undefined;
  afterAll(() => {
    if (dir) fs.rmSync(dir, { recursive: true, force: true });
  });
  const pack = (id: string) => ({ name: moduleStorePath(device, id), file: moduleArtifact(device, id) });
  return runtimeRig(device, name, {
    lifecycle: 'fresh',
    image: { kind: 'daemon' },
    fresh: true,
    dsp: 'link',
    safety: { policy: 'off' },
    cards: {
      async cardImage() {
        // without SHOT the card has no machine of a module, so the machines service is not loaded: the stock firmware alone smooths
        const made = await storeSampleCard(device, {
          prefix: 'choice-words',
          name: 'choice-fixture',
          shotPack: withShot ? pack(shot) : pack('digikit/debug'),
          debugPack: pack('digikit/debug'),
          wav: toneWav(NOTE_SECONDS),
          extra: [],
          syx: resolveInputs(device, FIRMWARE[device]).syx,
        });
        dir = made.dir;
        return made.card;
      },
    },
  });
}

/** `body` with the SRC page of the selected track up. */
async function onSrcPage(rt: Rt, events: Awaited<ReturnType<Rt['listen']>>, body: () => Promise<void>) {
  await withViewObserver(rt.dk, events, async (base, generation) => {
    await landOnPage(rt, viewWatch(rt.dk, generation), 'SRC', base);
    await body();
  });
}

async function selectTrack(rt: Rt, track: number) {
  const { client } = rt.session;
  const keys = [rt.session.key('TRK'), rt.session.key(`TRIG ${track}`)];
  for (const key of keys) await client.inputButton(key, true);
  await client.runUntil({ elapsed: Number((await rt.session.status()).elapsed) + 40 * MS });
  for (const key of keys.toReversed()) await client.inputButton(key, false);
}

/**
 * The words at `addresses` now and after each further `every` instructions, `count` times. The daemon reads longs, so two words of one long are read together, and at
 * most 64 longs a call: one call for a window, as between two calls the emulator runs on by a part of a chunk.
 */
async function blocks(rt: Rt, addresses: number[], count: number, every = BLOCK): Promise<number[][]> {
  const longs = [...new Set(addresses.map((a) => (a & ~3) >>> 0))];
  const r = await rt.session.client.memSample(longs, every, count);
  const at = addresses.map((a) => longs.indexOf((a & ~3) >>> 0));
  return r.samples.map((s) => addresses.map((a, i) => (a & 2 ? s.values[at[i]!]! & 0xffff : s.values[at[i]!]! >>> 16) & 0xffff));
}

/**
 * The control change that moves each word on the stock track, by the knob position of SHOT that holds the word (manuals, "MIDI implementation"; read on the emulator).
 * The stock track of the Digitone II has no parameter on the word of SHOT's first position.
 */
const CHOICE_CC: Record<Device, Partial<Record<number, number>>> = { dt2: { 1: 17, 5: 21 }, dn2: { 5: 45 }, st: { 1: 21, 4: 23 } };

/**
 * Every word of the stock track's smoothed row while the words that would be choices on SHOT (`slots`, knob positions) are moved: by the knob, by MIDI and by an LFO
 * that each note starts again. The words are read `FINE` times a block. For a MIDI byte and a note the emulator is paused while it is sent, so the first read is
 * before the firmware takes it: a running emulator goes on for some blocks between two calls, and the glide would be read from a later step.
 * - MIDI: each word once a block, from the block in which the firmware takes the control change, and how many blocks late the first step comes (`late`: the
 *   smoother steps once a block, so 0 is the first block that it can).
 * - LFO: the values that each word takes in turn, without the value at rest (the LFO starts from where it stood): the place of a note's LFO in a block depends on how
 *   busy the firmware is.
 * - knob: each word at rest, turned to the end of its range (how many counts the firmware takes of a turn depends on how busy it is).
 */
async function stockGlide(device: Device, rt: Rt, events: Events, slots: number[]): Promise<{ words: Record<string, number[][]>; glides: Record<string, Glide> }> {
  const { smoothed, raw, row, header } = ROWS[device];
  // the Digitone II has a row for each voice, not for each track: the stock track's first note takes the first voice
  const trackRow = device === 'dn2' ? 0 : STOCK_TRACK - 1;
  const addresses = Array.from({ length: (row - header) / 2 }, (_, i) => smoothed + row * trackRow + header + 2 * i);
  // a new note takes the next voice there: under the LFO, which a note starts, the choice words of every voice are read
  const lfoAddresses = device === 'dn2' ? Array.from({ length: 16 }, (_, r) => slots.map((slot) => smoothed + row * r + header + 2 * knobIndex(device, slot))).flat() : addresses;
  const { session } = rt;
  const midi = emuMidiSink((method, params) => rpc(session, method, params));
  const send = (status: number, a: number, b: number) => midi.send(Uint8Array.from([status + STOCK_TRACK - 1, a, b]));
  const cc = (n: number, v: number) => send(0xb0, n, v);
  const note = () => send(0x90, 60, 100);
  const stored = async (slot: number) => soundWord(rt, device, STOCK_TRACK, knobIndex(device, slot));
  // some words are written twice, a part of a block apart
  const fine = (read: number[], count: number, perBlock = FINE) => blocks(rt, read, count * perBlock, BLOCK / perBlock);
  /** The values that each word takes in turn over `rows`. */
  const inTurn = (rows: number[][]) => rows[0]!.map((_, i) => rows.map((r) => r[i]!).filter((v, n, all) => n === 0 || v !== all[n - 1]));
  /** The reads of `read` over 300 blocks from before the firmware takes `act`. */
  const whole = async (act: () => Promise<unknown>, read: number[], perBlock = FINE) => {
    await rpc(session, 'run.mode', { mode: 'paused' });
    try {
      await act();
      return await fine(read, 300, perBlock);
    } finally {
      await rpc(session, 'run.mode', { mode: 'free' });
    }
  };
  const glides: Record<string, Glide> = {};
  /** The glide by control change `n` to `v` of the word of knob `slot`, each word once a block (`blockGlide`). */
  const glide = async (slot: number, n: number, v: number) => {
    const word = knobIndex(device, slot);
    const rows = await whole(() => cc(n, v), [...addresses, raw + row * trackRow + header + 2 * word], FINE_GLIDE);
    const { words, late, taken, first } = blockGlide(rows, word);
    console.info(`choice-words ${device}: midi ${slot}: ${first - taken} reads from the control change to the first step, ${FINE_GLIDE} a block`);
    glides[`midi ${slot}`] = { words, late };
    return words;
  };
  /** The words at rest: the filter holds the sound. */
  const rest = () => blocks(rt, addresses.slice(0, 1), 3000);
  // a note, so that the frame builder's copy holds the track's sound
  await note();
  await rest();
  // each word up and down once, so that two boots come to rest from the same side: the filter keeps a fraction of a unit, and a voice of the Digitone II that was
  // SHOT's holds its choice without one
  for (const n of Object.values(CHOICE_CC[device]))
    for (const v of [3, 0]) {
      await cc(n!, v);
      await rest();
    }
  const out: Record<string, number[][]> = {};
  await selectTrack(rt, STOCK_TRACK);
  // by the knob on the Digitakt II: on the others the encoder at that place of the stock track's page turns another word
  await onSrcPage(rt, events, async () => {
    for (const slot of device === 'dt2' ? slots : []) {
      const before = await stored(slot);
      // to the end of the range; a word that is at that end goes to the other
      const end = before >> 8 > 1 ? 0 : STOCK_KNOB_MAX[slot]!;
      // one event is not enough: from rest the firmware swallows the first event of 16 detents (finding 201), and events far apart move the length by 16 of 0x7800 each
      const turns = Array.from({ length: 40 }, (_, i) => ({ at_instr: (i + 1) * 10 * MS, turn: encoder(`ENC ${'ABCDEFGH'[slot]!}`), detents: end ? 16 : -16 }));
      for (let n = 0; n < 5 && (await stored(slot)) !== end; n++) {
        await session.client.inputSchedule(turns, true);
        await rest();
      }
      expect(await stored(slot), `the knob takes the word of knob ${slot} of the stock track to its end`).toBe(end);
      out[`knob ${slot}`] = inTurn(await fine(addresses, 2)).map((values) => [...new Set(values)].toSorted((a, b) => a - b));
    }
  });
  for (const slot of slots) {
    const n = CHOICE_CC[device][slot];
    if (n === undefined) continue;
    const before = await stored(slot);
    out[`midi ${slot}`] = await glide(slot, n, before >> 8 > 1 ? 0 : 3);
    expect(await stored(slot), `MIDI moves the word of knob ${slot} of the stock track`).not.toBe(before);
    await rest();
  }
  // LFO 1: trigger mode, a fast rate, full depth, on each of the words, from the bottom of its range; a note starts it
  for (const slot of slots) {
    const n = CHOICE_CC[device][slot];
    if (n !== undefined) await cc(n, 0);
    for (const [lfo, v] of [[LFO_SPEED_CC, 112], [103, 5], [105, knobIndex(device, slot)], [107, 0], [108, 1], [109, 127]] as const) await cc(lfo, v);
    await send(0x80, 60, 0);
    await rest();
    out[`lfo ${slot}`] = inTurn(await whole(note, lfoAddresses)).map((values) => values.slice(1, 200));
    await cc(109, 64);
    await rest();
  }
  await send(0x80, 60, 0);
  return { words: out, glides };
}

for (const device of ['dt2', 'dn2', 'st'] as const) {
  describeOn(device, `a choice of SHOT reaches the voice whole on the ${device}`, () => {
    const profile = deviceProfile(device) as unknown as {
      fx: { lfo_frame: number; lfo_frame_stride: number };
      adapter?: { machine?: { param_slots: number[] } };
      modules: { knobs: { param_slots: number[] } };
    };
    const handle = rigFor(device, 'SHOT choice words', true).fresh();
    const stockHandle = rigFor(device, 'stock track without the service', false).fresh();
    afterAll(() => handle.runtime.session.keepDiagnostics());
    const slots = profile.adapter?.machine?.param_slots ?? profile.modules.knobs.param_slots;
    // the knob positions that SMP and PLAY of SHOT take
    const choiceSlots = [slots[0]!, slots[3]!];
    let withService: Awaited<ReturnType<typeof stockGlide>> = { words: {}, glides: {} };

    test(`PLAY and SMP go whole to the voice on the ${device}`, async () => {
      const rt = handle.runtime;
      await expectRuntimeBoot(rt);
      const events = await rt.listen({ fromBoot: true });
      const assigned = await events.until('MACHINE_TYPE_ASSIGNED', (e) => ((e.args[0]! >>> 0) & 0xffffff) === machineHash(shot, 'shot'), { withinMs: 1000 });
      const setup = trackSetup(rt.dk, events, { ready: { clock: rt.clock, withinMs: 30_000 }, runTime: { first: dynamicRange(device)[0], modules: () => rt.dk.modules() } });
      await setup.setMachine(0, assigned.args[1]!);
      // before any note or turn, so that both runs reach the stock turn with the same history (the keys and the encoders remember theirs)
      withService = await stockGlide(device, rt, events, choiceSlots);
      await selectTrack(rt, 1);
      const { session, ui } = rt;
      const { client } = session;
      const [SMP, START, END, PLAY] = slots.slice(0, 4).map((slot) => knobIndex(device, slot)) as [number, number, number, number];
      const stored = async (index: number) => (await soundWord(rt, device, 1, index)) >> 8;
      const midi = emuMidiSink((method, params) => rpc(session, method, params));
      // a voice slot shows itself by the velocity of its note (the Digitone II takes a new slot for every note)
      const nslots = device === 'dn2' ? 16 : 1;
      const velocityAt = (slot: number) => (device === 'st' ? 0x80002170 + 2 * slot : profile.fx.lfo_frame - 0xda + 0x34 + 2 * slot);
      /** The halfword of the word `index` in the frame the voice reads. The Syntakt sends word 5 of a voice as 0x7f00 minus the value (finding 173). */
      const frameAt = (index: number, slot: number) =>
        device === 'st' ? 0x80002000 + 0x14 * slot + 2 * (index - 17) : profile.fx.lfo_frame + profile.fx.lfo_frame_stride * slot + 2 * (index - 25);
      const decode = (index: number, w: number) => (device === 'st' && index - 17 === 5 ? (0x7f00 - w) & 0xffff : w);
      type Sample = { velocity: number[]; words: number[] };
      const sample = async (index: number, count: number): Promise<Sample[]> => {
        const addresses = [...Array.from({ length: nslots }, (_, s) => velocityAt(s)), ...Array.from({ length: nslots }, (_, s) => frameAt(index, s))];
        return (await blocks(rt, addresses, count)).map((w) => ({ velocity: w.slice(0, nslots), words: w.slice(nslots).map((x) => decode(index, x)) }));
      };
      let velocity = 60;
      const noteOn = async () => {
        velocity += 1;
        await midi.send(Uint8Array.from([0x90, 60, velocity]));
      };
      const noteOff = () => midi.send(Uint8Array.from([0x80, 60, 0]));
      const noteIn = (s: Sample[]) => {
        const block = s.findIndex((x) => x.velocity.includes(velocity << 8));
        expect(block, 'the note reaches the frame').toBeGreaterThanOrEqual(0);
        return { block, slot: s[block]!.velocity.indexOf(velocity << 8) };
      };
      // the knob offers its options in an order that is not the order of the values
      const offered = playOffered();
      const rank = (index: number, unit: number) => {
        if (index !== PLAY) return unit;
        expect(offered, 'PLAY holds a value that it offers').toContain(unit);
        return offered.indexOf(unit);
      };
      /** One scheduled turn towards `to`, sampled while it happens. */
      const turnOnce = async (index: number, to: number): Promise<Sample[]> => {
        const detents = rank(index, to) > rank(index, await stored(index)) ? 4 : -4;
        await client.inputSchedule([{ at_instr: MS, turn: encoder(index === PLAY ? 'ENC B' : 'ENC D'), detents }], true);
        return sample(index, 150);
      };
      const turnTo = async (index: number, to: number, tail = 20): Promise<Sample[]> => {
        const out: Sample[] = [];
        for (let n = 0; (await stored(index)) !== to; n++) {
          if (n > 40) throw new Error(`the knob does not reach ${to} (stored ${await stored(index)})`);
          out.push(...(await turnOnce(index, to)));
        }
        out.push(...(await sample(index, tail)));
        return out;
      };

      /** Under a held note, turns from `from` to `to`: the voice's word is one of the choices turned through in every block. */
      const held = async (index: number, from: number, to: number) => {
        await turnTo(index, from);
        await noteOn();
        const { slot } = noteIn(await sample(index, 20));
        const seen: number[] = [];
        const through = new Set<number>([from << 8]);
        for (let n = 0; (await stored(index)) !== to; n++) {
          if (n > 40) throw new Error(`the knob does not reach ${to}`);
          seen.push(...(await turnOnce(index, to)).map((x) => x.words[slot]!));
          through.add((await stored(index)) << 8);
        }
        seen.push(...(await sample(index, 250)).map((x) => x.words[slot]!));
        console.info(`choice-words ${device}: held ${from}->${to}: ${hex(seen)}`);
        expect.soft(seen.filter((w) => !through.has(w)), `no word between the choices from ${from} to ${to}`).toEqual([]);
        expect.soft(seen.at(-1), `the word ends at ${to}`).toBe(to << 8);
        await noteOff();
        await sample(index, 75);
      };
      /** A note right after the sound took `to`: whole from its first block. */
      const fresh = async (index: number, from: number, to: number) => {
        await turnTo(index, from, 320);
        for (let n = 0; (await stored(index)) !== to; n++) {
          if (n > 40) throw new Error(`the knob does not reach ${to}`);
          await turnOnce(index, to);
        }
        await noteOn();
        const s = await sample(index, 40);
        const { block, slot } = noteIn(s);
        const first = s[block]!.words[slot]!;
        console.info(`choice-words ${device}: new note ${from}->${to}: ${first.toString(16)}`);
        expect.soft(first, `a note after the turn from ${from} to ${to}`).toBe(to << 8);
        await noteOff();
        await sample(index, 75);
      };

      /**
       * Step locks of PLAY, SMP, START and END on step 1 of track 3 (which has no trig in the stock project), by their knobs under the held step key: the sound stays, the
       * voice takes each locked word at the step, the two choices with no word between.
       */
      async function lockStep() {
        await setup.setMachine(LOCK_TRACK - 1, assigned.args[1]!);
        await selectTrack(rt, LOCK_TRACK);
        const locks = [
          // the stock turn of the Digitakt II's PLAY row takes single small turns as rest: 16 counts each step it
          { name: 'PLAY', index: PLAY, encoder: 'ENC B', detents: -16, choice: true },
          { name: 'SMP', index: SMP, encoder: 'ENC D', detents: 4, choice: true },
          { name: 'START', index: START, encoder: 'ENC E', detents: 4, choice: false },
          { name: 'END', index: END, encoder: 'ENC H', detents: -4, choice: false },
          // the Syntakt voice's frame does not carry the sample slot of a locked step as the stored word
        ].filter((lock) => device !== 'st' || lock.name !== 'SMP');
        const sound = () => Promise.all(locks.map((lock) => soundWord(rt, device, LOCK_TRACK, lock.index)));
        const before = await sound();
        const turns = scheduledTurns(session, rt.clock);
        await onSrcPage(rt, events, async () => {
          await toKnobPage();
          const shown = JSON.stringify(await grid(session));
          await tapMode(rt, 'RECORD');
          await ui.tap('TRIG 1', { holdMs: 40, until: { state: () => grid(session), done: (x) => JSON.stringify(x) !== shown, what: 'the trig press changes the screen', withinMs: 5000 } });
          const step = session.key('TRIG 1');
          await client.inputButton(step, true);
          for (const lock of locks) for (let i = 0; i < 8; i++) await turns.burst(lock.encoder, 1, lock.detents);
          await client.inputButton(step, false);
          await tapMode(rt, 'RECORD');
        });
        expect(await sound(), 'the sound keeps its words under the locks').toEqual(before);
        // a note on the track: the frame takes the track's sound. The Digitone II gives a note its own voice: that one has the velocity
        const note = device === 'dn2' ? await (async () => {
          velocity += 1;
          await midi.send(Uint8Array.from([0x90 + LOCK_TRACK - 1, 60, velocity]));
          const seen = await sample(PLAY, 300);
          await midi.send(Uint8Array.from([0x80 + LOCK_TRACK - 1, 60, 0]));
          return noteIn(seen).slot;
        })() : LOCK_TRACK - 1;
        if (device !== 'dn2') {
          await midi.send(Uint8Array.from([0x90 + LOCK_TRACK - 1, 60, 90]));
          await blocks(rt, [frameAt(PLAY, note)], 300);
          await midi.send(Uint8Array.from([0x80 + LOCK_TRACK - 1, 60, 0]));
        }
        await blocks(rt, [frameAt(PLAY, note)], 300);
        // PLAY pressed while the frame is sampled: a word holds the sound's value until the locked step plays, and the lock's until the next trig
        const play = session.key('PLAY');
        await client.inputSchedule([{ at_instr: 100 * BLOCK, button: play, down: true }, { at_instr: 140 * BLOCK, button: play, down: false }], true);
        // the voice slots read: the track's own, on the Digitone II every slot
        const read = device === 'dn2' ? Array.from({ length: nslots }, (_, s) => s) : [LOCK_TRACK - 1];
        const addresses = [...read.map(velocityAt), ...locks.flatMap((lock) => read.map((s) => frameAt(lock.index, s)))];
        const played = await blocks(rt, addresses, 3000);
        await client.inputTap(session.key('STOP'), 40 * MS);
        for (let n = 0; n < nslots; n++) {
          const v = hex(played.map((b) => b[n]!));
          console.info(`choice-words ${device}: step lock: slot ${read[n]} velocity ${v}; ${locks.map((lock, i) => `${lock.name} ${hex(played.map((b) => decode(lock.index, b[nslots * (i + 1) + n]!)))}`).join('; ')}`);
        }
        // the trig of the step takes the default velocity 100
        const slot = device === 'dn2' ? (played.find((b) => b.slice(0, nslots).includes(0x6400))?.indexOf(0x6400) ?? -1) : 0;
        expect(played.map((b) => b[slot]), 'the locked step plays').toContain(0x6400);
        // the Digitone II hands a voice on to later notes: read it at its note-on; a track of the others holds the lock until its next trig
        const at = device === 'dn2' ? played.findIndex((x) => x[slot] === 0x6400) + 2 : played.length - 1;
        for (const [i, lock] of locks.entries()) {
          const words = played.map((b) => decode(lock.index, b[nslots * (i + 1) + slot]!));
          const locked = words[at]!;
          expect.soft(locked, `${lock.name}: the voice takes the lock ${hex(words)}`).not.toBe(before[i]);
          // a number can hold a fraction, and the Digitone II hands the voice on: a choice is whole, with no word between
          const fraction = lock.choice ? locked & 0xff : 0;
          const between = lock.choice && device !== 'dn2' ? words.filter((w) => w !== before[i] && w !== locked) : [];
          expect.soft(fraction, `${lock.name}: the lock is a whole value`).toBe(0);
          expect.soft(between, `${lock.name}: no word between: ${hex(words)}`).toEqual([]);
        }
      }
      /** PLAY and SMP are on the first of SHOT's two pages (its slot picture shows there), on encoders B and D. */
      async function toKnobPage() {
        for (let press = 0; press < 3 && placeOf(await grid(session), 'play/slot', true) === undefined; press++) {
          const shown = JSON.stringify(await grid(session));
          await ui.tap('SRC', { holdMs: 40, until: { state: () => grid(session), done: (x) => JSON.stringify(x) !== shown, what: 'the SRC key changes the screen', withinMs: 5000 } });
        }
      }

      await onSrcPage(rt, events, async () => {
        await toKnobPage();
        await held(PLAY, FWD, FWD_LOOP);
        await held(PLAY, FWD_LOOP, FWD);
        await fresh(PLAY, FWD, FWD_LOOP);
        await turnTo(PLAY, FWD);
        await held(SMP, 0, SMP_TO);
        await fresh(SMP, 0, SMP_TO);
      });
      await lockStep();
    }, 900_000);

    test(`a stock track glides bit for bit as without the service on the ${device}`, async () => {
      const rt = stockHandle.runtime;
      await expectRuntimeBoot(rt);
      const { words: without, glides } = await stockGlide(device, rt, await rt.listen({ fromBoot: true }), choiceSlots);
      const still = Object.entries(without).filter(([run, words]) => !run.startsWith('knob') && words.every((values) => new Set(values).size <= 2));
      expect(still.map(([run]) => run), 'in every run a word glides over many values').toEqual([]);
      expect(Object.keys(withService.words)).toEqual(Object.keys(without));
      // on the Digitone II the voice and the LFO's place at a note differ from boot to boot, also with the copy taken out: of an LFO run only that the LFO moves a
      // choice's word, in some voice, can be compared
      const byMove = (run: string) => device === 'dn2' && run.startsWith('lfo');
      const moved = (words: number[][]) => words.some((values) => values.length > 2);
      for (const [run, words] of Object.entries(without)) {
        const got = withService.words[run]!;
        const differ = byMove(run)
          ? [moved(words), moved(got)].flatMap((ok, side) => (ok ? [] : [`the LFO moves no choice's word ${side ? 'with' : 'without'} the service`]))
          : run.startsWith('midi')
            ? glideDifferences(glides[run]!, withService.glides[run]!)
            : valueDifferences(words, got);
        expect.soft(differ, `${run}: every word of the stock track`).toEqual([]);
      }
    }, 900_000);
  });
}
