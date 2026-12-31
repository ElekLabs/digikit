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
import { grid } from '@digi/regression/runtime/glyph-screen.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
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

type Device = 'dt2' | 'dn2' | 'st';
type Rt = ReturnType<ReturnType<typeof runtimeRig>['fresh']>['runtime'];

/** The firmware's smoothed copy of the tracks' knob words (finding 04, "The smoother"): where track 1 begins and the bytes of a track. */
const SMOOTHED: Record<Device, { at: number; row: number }> = {
  dt2: { at: 0x80005b50, row: 0x8e },
  dn2: { at: 0x800068e4, row: 0xca },
  st: { at: 0x80006348, row: 0x8e },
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

/** One knob step list on the SRC page of `track`, and the SRC page up. */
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

/** The words at `addresses` once a block, `count` blocks long. */
async function blocks(rt: Rt, addresses: number[], count: number): Promise<number[][]> {
  const r = await rt.session.client.memSample(
    addresses.map((a) => (a & ~3) >>> 0),
    BLOCK,
    count,
  );
  return r.samples.map((s) => addresses.map((a, i) => (a & 2 ? s.values[i]! & 0xffff : s.values[i]! >>> 16) & 0xffff));
}

/** The SRC knobs of the stock track as the smoother's output holds them, block by block, over one turn of knob B. */
async function stockGlide(device: Device, rt: Rt): Promise<number[][]> {
  await expectRuntimeBoot(rt);
  const events = await rt.listen({ fromBoot: true });
  const { at, row } = SMOOTHED[device];
  const addresses = Array.from({ length: (row - 0x22) / 2 }, (_, i) => at + row * (STOCK_TRACK - 1) + 0x22 + 2 * i);
  await selectTrack(rt, STOCK_TRACK);
  const rows: number[][] = [];
  await onSrcPage(rt, events, async () => {
    // a second of rest, so the filter holds its value
    await blocks(rt, addresses, 750);
    const before = (await blocks(rt, addresses, 1))[0]!;
    await rt.session.client.inputSchedule([{ at_instr: MS, turn: encoder('ENC B'), detents: 4 }], true);
    const after = await blocks(rt, addresses, 400);
    const first = after.findIndex((words) => words.some((w, i) => w !== before[i]));
    expect(first, 'the turn moves a word of the stock track').toBeGreaterThanOrEqual(0);
    rows.push(before, ...after.slice(first, first + 300));
  });
  return rows;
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
          if (n > 40) throw new Error(`the knob does not reach ${to}`);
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
          await turnOnce(index, to).then(() => undefined);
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

      await onSrcPage(rt, events, async () => {
        // PLAY is on the first of SHOT's two pages, and both have it on encoder B
        await held(PLAY, FWD, FWD_LOOP);
        await held(PLAY, FWD_LOOP, FWD);
        await fresh(PLAY, FWD, FWD_LOOP);
        await turnTo(PLAY, FWD);
        await held(SMP, 0, SMP_TO);
        await fresh(SMP, 0, SMP_TO);
      });

      // a step lock arrives whole as before: PLAY locked to the forward loop on step 1, the sound stays FWD
      if (device === 'dt2') {
          await onSrcPage(rt, events, async () => {
            await turnTo(PLAY, FWD, 320);
            const turns = scheduledTurns(session, rt.clock);
            const before = JSON.stringify(await grid(session));
            await tapMode(rt, 'RECORD');
            await ui.tap('TRIG 1', { holdMs: 40, until: { state: () => grid(session), done: (s) => JSON.stringify(s) !== before, what: 'the trig press changes the screen', withinMs: 5000 } });
            const step = session.key('TRIG 1');
            await client.inputButton(step, true);
            await turns.burst('ENC B', 1, -4);
            await client.inputButton(step, false);
            await tapMode(rt, 'RECORD');
          });
          expect(await stored(PLAY), 'the sound keeps PLAY under the lock').toBe(FWD);
          await tapMode(rt, 'PLAY');
          await pollEmulated(session, () => sample(PLAY, 1), (s) => s[0]!.words[0] === FWD_LOOP << 8, { emulatedMs: 8000, intervalMs: 5, message: () => 'the locked step never reaches the frame' });
          const locked = (await sample(PLAY, 3000)).map((x) => x.words[0]!);
          await client.inputTap(session.key('STOP'), 40 * MS);
          console.info(`choice-words ${device}: step lock: ${hex(locked)}`);
          expect.soft(locked.filter((w) => w !== FWD << 8 && w !== FWD_LOOP << 8), 'a lock of a choice has no word between').toEqual([]);
      }

      withService = await stockGlide(device, rt);
    }, 900_000);

    test(`a stock track glides bit for bit as without the service on the ${device}`, async () => {
      const without = await stockGlide(device, stockHandle.runtime);
      expect(without.length, 'the stock firmware smooths the turn over many blocks').toBeGreaterThan(100);
      expect(new Set(without.map((w) => w.join())).size, 'the turned word glides').toBeGreaterThan(20);
      expect(withService).toEqual(without);
    }, 900_000);
  });
}
