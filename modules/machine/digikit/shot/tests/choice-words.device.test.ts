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
import { storeSampleCard } from './store-sample-card.ts';
import { NOTE_SECONDS, tapMode, toneWav } from './wave-playhead.ts';

// A choice of a machine of ours (PLAY is a list, SMP a sample slot) reaches the voice whole: the firmware smooths every knob word once a block, which would play the values
// between two choices for a time. Only the firmware shows the words its frame builder sends. A track with a stock machine keeps the firmware's smoothing, bit for bit.

const shot = 'digikit/shot';
/** 32 frames at 48 kHz at 132000 instructions a millisecond. */
const BLOCK = 88_000;
const [REV, FWD, FWD_LOOP] = [0, 3, 7];
const SMP_TO = 3;
const STOCK_TRACK = 2;
const LOCK_TRACK = 3;
const LFO_SPEED_CC = 102;

type Device = 'dt2' | 'dn2' | 'st';
type Rt = ReturnType<ReturnType<typeof runtimeRig>['fresh']>['runtime'];

/** The firmware's smoothed copy of the tracks' knob words (finding 04, "The smoother"): where track 1 begins, the bytes of a track and the bytes before its words. */
const ROWS: Record<Device, { smoothed: number; row: number; header: number }> = {
  dt2: { smoothed: 0x80005b50, row: 0x8e, header: 0x22 },
  dn2: { smoothed: 0x800068e4, row: 0xca, header: 0x22 },
  st: { smoothed: 0x80006348, row: 0x8e, header: 0x1c },
};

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

/** The words at `addresses` every `every` instructions, `count` times. The daemon reads longs, so two words of one long are read together. */
async function blocks(rt: Rt, addresses: number[], count: number, every = BLOCK): Promise<number[][]> {
  const longs = [...new Set(addresses.map((a) => (a & ~3) >>> 0))];
  const r = await rt.session.client.memSample(longs, every, count);
  const at = addresses.map((a) => longs.indexOf((a & ~3) >>> 0));
  return r.samples.map((s) => addresses.map((a, i) => (a & 2 ? s.values[at[i]!]! & 0xffff : s.values[at[i]!]! >>> 16) & 0xffff));
}

/**
 * The first words of the stock track's LFO 1 (its speed among them) as the smoother's output holds them after a new speed over MIDI: for each word, the values it
 * takes in turn. The sample's place in the block differs from boot to boot, so the run compares the values a word takes, not the block that shows them.
 */
async function stockGlide(device: Device, rt: Rt): Promise<number[][]> {
  await expectRuntimeBoot(rt);
  const { smoothed, row, header } = ROWS[device];
  // the Digitone II has a row for each voice, not for each track, and a new note takes the next one: every row is read
  const rowsOfTrack = device === 'dn2' ? Array.from({ length: 16 }, (_, r) => r) : [STOCK_TRACK - 1];
  const addresses = rowsOfTrack.flatMap((r) => [0, 1, 2, 3].map((i) => smoothed + row * r + header + 2 * i));
  const midi = emuMidiSink((method, params) => rpc(rt.session, method, params));
  const send = (status: number, a: number, b: number) => midi.send(Uint8Array.from([status + STOCK_TRACK - 1, a, b]));
  // a note, so that the frame builder's copy holds the track's sound; then two seconds of rest, so the filter holds it
  await send(0x90, 60, 100);
  await blocks(rt, addresses, 300);
  await send(0x80, 60, 0);
  await blocks(rt, addresses, 3000);
  await send(0xb0, LFO_SPEED_CC, 20);
  // the filter comes to rest well within a second; read twice a block, so that no value of a word is missed
  const rows = await blocks(rt, addresses, 3000, BLOCK / 2);
  return addresses.map((_, i) => rows.map((r) => r[i]!).filter((v, n, all) => n === 0 || v !== all[n - 1]));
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
    let withService: number[][] = [];

    test(`PLAY and SMP go whole to the voice on the ${device}`, async () => {
      const rt = handle.runtime;
      await expectRuntimeBoot(rt);
      const events = await rt.listen({ fromBoot: true });
      const assigned = await events.until('MACHINE_TYPE_ASSIGNED', (e) => ((e.args[0]! >>> 0) & 0xffffff) === machineHash(shot, 'shot'), { withinMs: 1000 });
      const setup = trackSetup(rt.dk, events, { ready: { clock: rt.clock, withinMs: 30_000 }, runTime: { first: dynamicRange(device)[0], modules: () => rt.dk.modules() } });
      await setup.setMachine(0, assigned.args[1]!);
      // before any note or turn, so that both runs reach the stock turn with the same history (the keys and the encoders remember theirs)
      withService = await stockGlide(device, rt);
      const { session, ui } = rt;
      const { client } = session;
      const slots = profile.adapter?.machine?.param_slots ?? profile.modules.knobs.param_slots;
      const [SMP, PLAY] = [knobIndex(device, slots[0]!), knobIndex(device, slots[3]!)];
      const stored = async (index: number) => (await soundWord(rt, device, 1, index)) >> 8;
      const midi = emuMidiSink((method, params) => rpc(session, method, params));
      // a voice slot shows itself by the velocity of its note (the Digitone II takes a new slot for every note)
      const nslots = device === 'dn2' ? 16 : 1;
      const velocityAt = (slot: number) => (device === 'st' ? 0x80002170 : profile.fx.lfo_frame - 0xda + 0x34 + 2 * slot);
      /** The halfword of the word `index` in the frame the voice reads. The Syntakt sends word 5 of a voice as 0x7f00 minus the value (finding 173). */
      const frameAt = (index: number, slot: number) => (device === 'st' ? 0x80002000 + 2 * (index - 17) : profile.fx.lfo_frame + profile.fx.lfo_frame_stride * slot + 2 * (index - 25));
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
      // the knob offers REV, REV.L, FWD.L and FWD: not the order of the values
      const ORDER = [REV, 6, FWD_LOOP, FWD];
      const rank = (index: number, unit: number) => (index === PLAY ? ORDER.indexOf(unit) : unit);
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
       * A step lock arrives whole as before: the sample slot locked on step 1 of track 3 (which has no trig in the stock project), the sound stays at 0. PLAY takes no
       * step lock.
       */
      async function lockStep() {
        await setup.setMachine(LOCK_TRACK - 1, assigned.args[1]!);
        await selectTrack(rt, LOCK_TRACK);
        const smpOf = async () => (await soundWord(rt, device, LOCK_TRACK, SMP)) >> 8;
        const turns = scheduledTurns(session, rt.clock);
        await onSrcPage(rt, events, async () => {
          await toKnobPage();
          const before = JSON.stringify(await grid(session));
          await tapMode(rt, 'RECORD');
          await ui.tap('TRIG 1', { holdMs: 40, until: { state: () => grid(session), done: (x) => JSON.stringify(x) !== before, what: 'the trig press changes the screen', withinMs: 5000 } });
          const step = session.key('TRIG 1');
          await client.inputButton(step, true);
          for (let i = 0; i < 8; i++) await turns.burst('ENC D', 1, 4);
          await client.inputButton(step, false);
          await tapMode(rt, 'RECORD');
        });
        expect(await smpOf(), 'the sound keeps SMP under the lock').toBe(0);
        // a note on the track: the frame takes the track's sound (SMP 0)
        await midi.send(Uint8Array.from([0x90 + LOCK_TRACK - 1, 60, 100]));
        await blocks(rt, [frameAt(SMP, LOCK_TRACK - 1)], 300);
        await midi.send(Uint8Array.from([0x80 + LOCK_TRACK - 1, 60, 0]));
        // PLAY pressed while the frame is sampled: the word holds the sound's value until the locked step plays, and the lock's until the next trig
        const play = session.key('PLAY');
        await client.inputSchedule([{ at_instr: 100 * BLOCK, button: play, down: true }, { at_instr: 140 * BLOCK, button: play, down: false }], true);
        const words = (await blocks(rt, [frameAt(SMP, LOCK_TRACK - 1)], 3000)).map((x) => x[0]!);
        await client.inputTap(session.key('STOP'), 40 * MS);
        console.info(`choice-words ${device}: step lock: ${hex(words)}`);
        expect.soft(words[0], 'the frame holds the sound before the step').toBe(0);
        expect.soft(words.at(-1), 'the locked step reaches the frame').toBeGreaterThan(0);
        expect.soft(words.filter((w) => w !== 0 && w !== words.at(-1)), `a lock of a choice has no word between: ${hex(words)}`).toEqual([]);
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
      // the frame builder of the Digitakt II is the one whose step lock was not measured before
      if (device === 'dt2') await lockStep();
    }, 900_000);

    test(`a stock track glides bit for bit as without the service on the ${device}`, async () => {
      const without = await stockGlide(device, stockHandle.runtime);
      // only the words that moved (on the Digitone II the row is the voice's, not the track's), and their last 200 values: the first block of the new value can fall
      // before the first sample
      const moved = (words: number[][]) => words.filter((values) => values.length > 1).map((values) => values.slice(-200));
      expect(Math.max(...moved(without).map((values) => values.length)), 'the turned word glides over many values').toBe(200);
      expect(moved(withService)).toEqual(moved(without));
    }, 900_000);
  });
}
