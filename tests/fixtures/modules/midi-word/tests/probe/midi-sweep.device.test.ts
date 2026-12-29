import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, test } from 'vitest';
import { encoder, word } from '@digi/test-support';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { portAnchorAddress } from '@digi/regression/runtime/device-data.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { cardPortTestFile, servicePath } from '@digi/regression/runtime/service-files.ts';
import { armTrace, readTrace } from '@digi/regression/runtime/pc-trace.ts';
import { panelKeys } from '@digi/regression/runtime/flows/panel-keys.ts';
import { soundWord } from '@digi/regression/runtime/machine-list.ts';

/**
 * Probe (finding 249, "Ways to set a stock knob"): the same sweep of one knob (filter frequency of track 1, DT2) by four ways, the live parameter sampled inside the emulator every
 * 0.5 ms. A: the leaf rewrites the CC and the stock handler does the rest. B: the leaf stores the value, the service's UI tick calls the setter. C: the knob turned on the panel.
 * D: the leaf calls the object's slot 13 in the MIDI task. Then D's call held on the cache's mutex while the service is reloaded, with and without the in-flight count.
 */
const SERVICE = 'midi-word';
const OUT = join(process.cwd(), '../../out/midi-probe');
const PERIOD = 42_240;
const EVERY = 66_000;
/** Byte offsets in the leaf's `midi_rw`. */
const RW = { mode: 24, table: 28, code: 540, objectOf: 544, set: 548, project: 552, ticks: 556, inFlight: 560, ignore: 564, hold: 568, held: 572, mutex: 576, lock: 580, unlock: 584, stall: 588 };
const FN = { objectOf: 0x40045582, set: 0x4003b570, lock: 0x40001608, unlock: 0x4000172a, cachePut: 0x400f3888 };
const LIVE_BASE = 0x80003340;
const CACHE_LIVE = 0x4002d7a4;
const CC = 74;
const CODE = 36;
const INDEX = 36;
const hex = (bytes: number[]) => bytes.map((b) => b.toString(16).padStart(2, '0')).join('');

cardRigs(
  'one knob set four ways',
  { dsp: 'link', devices: ['dt2'], roots: RT, symbols: CARD_SYMBOLS, initial: () => ({}), project: true, uploads: true, relaxFs: true, stallMs: 20_000 },
  (h) => {
    let rt: TestRuntime;
    const at = (name: string) => portAnchorAddress(h.device, FIRMWARE[h.device], name);
    const wordAt = () => at('cf.midi.site.status_table') + 0x2c;
    const peek = (address: number) => word(rt.session, address);
    const write = (address: number, bytes: string) => rpc(rt.session, 'mem.cf.write', { addr: address, hex: bytes });
    const long = (address: number, value: number) => write(address, (value >>> 0).toString(16).padStart(8, '0'));
    const din = (bytes: number[]) => rpc(rt.session, 'midi.in', { bytes: hex(bytes), period: PERIOD });
    let leaf = 0;
    let state = 0;

    const load = async (name: string) => {
      const ids = ['digikit/debug', 'test/midi-word-user'];
      rt = await h.load(name, { modules: [...ids, cardPortTestFile(h.device)], selection: ids.map((id) => moduleStorePath(h.device, id)) });
      await rt.session.client.step(400_000_000);
      await locate();
    };
    /** The leaf and its state now (both move at a reload), configured: CC 20 on channel 1 to the filter frequency of track 1, 0..127. */
    const locate = async () => {
      const word0 = await peek(wordAt());
      const count = word0 === at('cf.midi.fn.cc_handler') ? undefined : word0;
      leaf = count! + 12;
      state = (((await peek(leaf)) << 16) >>> 0) + ((await peek(leaf + 4)) >>> 16);
      await write(state + RW.table, hex([0xb0, 20, 0, CC, 0, 127, 0, 0]));
      await long(state + 0, 0x42936876);
      await long(state + 4, 0x42936872);
      await long(state + RW.code, CODE);
      await long(state + RW.objectOf, FN.objectOf);
      await long(state + RW.set, FN.set);
      await long(state + RW.project, at('cf.project.fn.singleton'));
      await long(state + RW.lock, FN.lock);
      await long(state + RW.unlock, FN.unlock);
      await long(wordAt(), leaf);
    };
    const mode = (m: number) => long(state + RW.mode, m);

    test('the same sweep by the four ways', async () => {
      await load('midi-sweep');
      // where the live word of the filter frequency is: the halfword of the SRAM array that follows two stock CCs
      const half = async (a: number) => ((await peek((a & ~3) >>> 0)) >>> (a & 2 ? 0 : 16)) & 0xffff;
      const candidates = [LIVE_BASE + 2 + 2 * (16 + INDEX), LIVE_BASE + 2 + 16 + INDEX, LIVE_BASE + 2 + 2 * (8 + INDEX)];
      let live = 0;
      for (const v of [83, 41]) {
        await din([0xb0, CC, v]);
        await rt.session.client.step(20_000_000);
        const found: number[] = [];
        for (let a = LIVE_BASE; a < LIVE_BASE + 0x400; a += 4) {
          const w = await peek(a);
          if (w >>> 16 === v << 8) found.push(a);
          if ((w & 0xffff) === v << 8) found.push(a + 2);
        }
        console.log(`midi-sweep live candidates for ${v}: ${JSON.stringify(found.map((a) => a.toString(16)))} guesses ${JSON.stringify(candidates.map((a) => a.toString(16)))}`);
        if (v === 83) live = found[0]!;
        else expect(found, 'the live word follows the CC').toContain(live);
      }
      console.log(`midi-sweep live word ${live.toString(16)}; sound word ${await soundWord(rt, 'dt2', 0 + 1, INDEX)}`);
      // the track sounds: a note held on channel 1 from here on
      await din([0x90, 60, 100]);
      await rt.session.client.step(20_000_000);

      // the knob on the panel: the filter page, and the encoder that moves this word
      await panelKeys(rt).tap('FLTR');
      await rt.session.client.step(40_000_000);
      const knob = 'ENC E';
      // one detent is 1/256 of a unit: what a knob of the panel moves depends on how fast it is turned
      for (const detents of [-8, 8, 30]) {
        const all = () => Promise.all([...Array(160).keys()].map((i) => soundWord(rt, 'dt2', 1, i)));
        const lives = () => Promise.all([...Array(64).keys()].map((i) => peek(LIVE_BASE + 4 * i)));
        const [a0, b0] = [await all(), await lives()];
        await armTrace(rt.session, { taskPtr: at('cf.rtos.value.current_tcb'), keep: 16, probes: [{ pc: 0x4003b570, label: 'set_value', stack: 8 }, { pc: CACHE_LIVE, label: 'live', stack: 4 }, { pc: 0x4006cf20, label: 'page_event', stack: 3 }, { pc: 0x4006c31a, label: 'turn23', stack: 5 }] });
        await rt.session.client.inputTurn(encoder(knob), detents);
        await rt.session.client.step(100_000_000);
        const [a1, b1] = [await all(), await lives()];
        console.log(`midi-sweep probe turn ${detents}: sound ${JSON.stringify(a1.flatMap((v, i) => (v !== a0[i] ? [[i, a0[i], v]] : [])))} live ${JSON.stringify(b1.flatMap((v, i) => (v !== b0[i] ? [[(LIVE_BASE + 4 * i).toString(16), b0[i]!.toString(16), v.toString(16)]] : [])))} hits ${JSON.stringify((await readTrace(rt.session)).hits.slice(0, 5).map((x) => [x.label, ...x.stack.map((w) => w.toString(16))]))}`);
      }
      const results: Record<string, unknown> = {};
      const series: Record<string, [number, number][]> = {};
      const sweep = async (way: 'A' | 'B' | 'C' | 'D', ms: number) => {
        await mode({ A: 0, B: 2, C: 0, D: 3 }[way]);
        await din([0xb0, CC, 0]);
        await rt.session.client.step(40_000_000);
        expect(await half(live), 'the sweep starts at 0').toBe(0);
        const bytesPer = Math.round((ms * 132_000) / 128 / PERIOD);
        const interval = bytesPer * PERIOD;
        /** When value v of the sweep arrives, in instructions from the start: the third byte of its message, or its detent. */
        const arrival: number[] = [];
        const ticks0 = await peek(state + RW.ticks);
        if (way === 'C') {
          for (let k = 1; k <= 127; k++) {
            arrival[k] = k * interval;
          }
          await rt.session.client.inputSchedule(arrival.flatMap((t, k) => (k ? [{ at_instr: t, turn: encoder(knob), detents: 1 }] : [])), true);
        } else {
          const bytes: number[] = [];
          for (let v = 0; v < 128; v++) {
            arrival[v] = (v * bytesPer + 3) * PERIOD;
            bytes.push(0xb0, 20, v, ...Array(bytesPer - 3).fill(0xfe));
          }
          await din(bytes);
        }
        const count = Math.ceil((127 * interval + 26_000_000) / EVERY);
        const got = await rt.session.client.memSample([(live & ~3) >>> 0], EVERY, count);
        const start = got.samples[0]!.at;
        const changes: [number, number][] = [];
        let last = 0;
        for (const s of got.samples) {
          const v = (((s.values[0]! as number) >>> (live & 2 ? 0 : 16)) & 0xffff) / 256;
          if (v !== last) changes.push([s.at - start, v]);
          last = v;
        }
        const ms_ = (x: number) => Math.round((x / 132_000) * 100) / 100;
        // a panel detent has no value of its own: its delay is from the last detent before the change
        const delays = changes.map(([t, v]) => t - ((way === 'C' ? arrival.filter((a) => a <= t).at(-1) : arrival[v]) ?? Number.NaN)).filter((x) => !Number.isNaN(x)).toSorted((a, b) => a - b);
        const steps = changes.map(([, v], i) => Math.abs(v - (i ? changes[i - 1]![1] : 0)));
        const ticks = (await peek(state + RW.ticks)) - ticks0;
        const result = {
          steps: changes.length,
          largest: Math.max(...steps),
          final: changes.at(-1)?.[1],
          delayMs: { median: ms_(delays[delays.length >> 1]!), max: ms_(delays.at(-1)!) },
          totalMs: ms_(changes.at(-1)![0]),
          tickMs: ticks ? ms_((count * EVERY) / ticks) : null,
          stored: (await soundWord(rt, 'dt2', 1, INDEX)) / 256,
        };
        results[`${way} ${ms}`] = result;
        series[`${way} ${ms}`] = changes.map(([t, v]) => [ms_(t), v]);
        console.log(`midi-sweep ${way} ${ms} ms ${JSON.stringify(result)}`);
      };
      for (const ms of [250, 1000] as const) for (const way of ['A', 'B', 'C', 'D'] as const) await sweep(way, ms);
      mkdirSync(OUT, { recursive: true });
      writeFileSync(join(OUT, 'midi-sweep.json'), JSON.stringify({ results, series }));
      await rt.session.expectNoFault('sweeps');
    });

    for (const counted of [true, false]) {
      test(`a reload while the direct call is blocked on the mutex, ${counted ? 'with' : 'without (negative control)'} the in-flight count`, async () => {
        await load(`midi-block-${counted}`);
        await mode(0);
        // the parameter cache: the first argument of its put
        await armTrace(rt.session, { taskPtr: at('cf.rtos.value.current_tcb'), keep: 8, probes: [{ pc: FN.cachePut, label: 'put', stack: 2 }] });
        await din([0xb0, 20, 10]);
        await rt.session.client.step(10_000_000);
        const cache = (await readTrace(rt.session)).hits[0]!.stack[1]!;
        await long(state + RW.ignore, counted ? 0 : 1);
        await long(state + RW.mutex, cache + 8);
        const oldState = state;
        const oldLeaf = leaf;
        const used = () => rt.session.client.status().then((x) => x.cf.phase);
        // the request goes out while the MIDI task still runs (USB SysEx is read by that task), and the take-down waits on the stall word
        await mode(3);
        await long(state + RW.hold, 0);
        for (let i = 0; (await peek(state + RW.held)) !== 0; i++) {
          if (i > 100) throw new Error('the tick did not release the mutex');
          await rt.session.client.step(2_000_000);
        }
        await long(state + RW.stall, 1);
        await h.usb(rt, async (dk) => {
          await dk.reload(servicePath(SERVICE));
          await long(oldState + RW.hold, 1);
          for (let i = 0; (await peek(oldState + RW.held)) !== 1; i++) {
            if (i > 100) throw new Error('the tick did not take the mutex');
            await rt.session.client.step(2_000_000);
          }
          await din([0xb0, 20, 90]);
          for (let i = 0; (await peek(oldState + RW.inFlight)) !== 1; i++) {
            if (i > 100) throw new Error('the call did not start');
            await rt.session.client.step(400_000);
          }
          await long(oldState + RW.stall, 0);
          await rt.session.client.step(400_000_000);
          const word1 = await peek(wordAt());
          const oldInFlight = await peek(oldState + RW.inFlight);
          console.log(`midi-sweep block counted=${counted}: after 3 s blocked: word ${word1.toString(16)} (leaf ${oldLeaf.toString(16)}, stock ${at('cf.midi.fn.cc_handler').toString(16)}), in flight ${oldInFlight}, held ${await peek(oldState + RW.held)}, phase ${await used()}`);
          if (counted) {
            expect([word1, oldInFlight], 'the take-down waits for the call').toEqual([oldLeaf, 1]);
            await long(oldState + RW.hold, 0);
          } else {
            expect(word1, 'the service is taken down and loaded again under the blocked call').not.toBe(oldLeaf);
          }
          let st = await dk.reloadState().catch((e: Error) => ({ phase: -1, error: e.message }));
          for (let i = 0; counted && i < 4_000 && st.phase !== 2; i++) st = await dk.reloadState();
          console.log(`midi-sweep block counted=${counted}: reload ${JSON.stringify(st)}`);
        });
        if (counted) {
          await rt.session.client.step(20_000_000);
          console.log(`midi-sweep block counted=true: stored ${(await soundWord(rt, 'dt2', 1, INDEX)) >>> 8}`);
          await rt.session.expectNoFault('released');
        } else {
          // the new copy's tick releases the mutex: the blocked task returns into the memory of the old copy
          await locate();
          await long(state + RW.mutex, cache + 8);
          await long(state + RW.held, 1);
          await rt.session.client.step(100_000_000);
          const st2 = await rt.session.client.status();
          console.log(`midi-sweep block counted=false: released; new leaf ${leaf.toString(16)} old ${oldLeaf.toString(16)}; phase ${st2.cf.phase} pc ${st2.cf.pc.toString(16)} error ${st2.cf.error}; faults ${JSON.stringify(await rt.session.faults().catch((e: Error) => e.message))}`);
        }
      });
    }
  },
);
