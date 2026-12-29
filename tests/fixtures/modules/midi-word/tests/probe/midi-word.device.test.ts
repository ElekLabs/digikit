import { expect, test } from 'vitest';
import { word } from '@digi/test-support';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { portAnchorAddress } from '@digi/regression/runtime/device-data.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { cardPortTestFile, servicePath } from '@digi/regression/runtime/service-files.ts';
import { bootInfo } from '@digi/regression/runtime/guest-mailbox.ts';
import { armTrace, readTrace, type TraceHit } from '@digi/regression/runtime/pc-trace.ts';

/**
 * Probe (finding 249): can the CC handler word of the MIDI task's status table be swapped for a leaf, and put back, with no park gate? The fixture service `midi-word` patches the
 * word; a control change stream runs on DIN and USB while the service is reloaded and another module is unloaded and loaded. Asserted per cycle: no CC reaches the stock
 * CC handler twice, USB loses none (DIN losses are counted against the control run), the quiet CCs set their values exactly, the word is the stock value or the service's leaf at each dispatch, no swap lands between the MIDI task's load of the word and its call
 * of the stock handler, and the leaf's counter agrees while the service is up. The forced cases stop the MIDI task at each instruction of that window and write the word there.
 */
const SERVICE = 'midi-word';
const USER = 'test/midi-word-user';
const OTHER = 'test/midi-word-other';
/** A CC that sets a knob of the track's sound on every device: the filter frequency on the Digitakt II, the amp decay elsewhere. */
const CC_KNOB = { dt2: 74, dn2: 86, st: 80 } as const;
/** The MIDI task's two dispatch loads, as offsets from the `lea` of the table that the port's site names (`src`): `movea.l (table,D0*4),A0` then `jsr (A0)`. */
const LOAD_A = 0x82;
const LOAD_B = 0xec;
const LEA = { dt2: 0x4011f0f6, dn2: 0x40120a6a, st: 0x40103e72 } as const;
const WIRE_PERIOD = 42_240;
/** The write of the firmware's `ParameterUpdateCache` (`void (cache, track, code, u16 value)`), where a CC of a sound parameter ends on DT2, DN2 and the Syntakt. */
const CACHE_WRITE = { dt2: 0x400f3888, dn2: 0x400f5264, st: 0x400c03f4 } as const;
/** Sequencer steps measured by the step timing case. */
const STEPS = 64;
type Owed = Record<'din' | 'usb', { tail: number[]; count: number }>;
const NOTHING_OWED: Owed = { din: { tail: [], count: 0 }, usb: { tail: [], count: 0 } };
/** What a freed leaf is reused as in the forced cases: `rts` over all of it, so a call into it returns without the stock handler. */
const FREED_FILL = '4e75'.repeat(6);

const hex = (bytes: number[]) => bytes.map((b) => b.toString(16).padStart(2, '0')).join('');

/** Cycles with the service (each reloads it) and of the control run without it, per device; DT2 takes them in blocks so that one test stays inside the backstop. */
const CYCLES = { dt2: 200, dn2: 20, st: 20 };
const CONTROL = { dt2: 50, dn2: 20, st: 20 };
const BLOCK = 50;

cardRigs(
  'the CC handler word swapped under a MIDI stream',
  { dsp: 'link', devices: ['dt2', 'dn2', 'st'], roots: RT, symbols: CARD_SYMBOLS, initial: () => ({}), uploads: true, relaxFs: true },
  (h) => {
    let rt: TestRuntime;
    /** Where the stock handler returns to after a USB dispatch, learned from the first one of this image. */
    let usbReturn: number | undefined;
    const dev = () => h.device as 'dt2' | 'dn2' | 'st';
    const cc = (channel: number, value: number) => [0xb0 | (channel - 1), CC_KNOB[dev()], value];
    const at = (name: string) => portAnchorAddress(h.device, FIRMWARE[h.device], name);
    const wordAt = () => at('cf.midi.site.status_table') + 0x2c;
    const stock = () => at('cf.midi.fn.cc_handler');
    const peek = (address: number) => word(rt.session, address);
    const queued = async (method: 'midi.in' | 'midi.usb.in') => (await rpc<{ queued: number }>(rt.session, method, { bytes: '' })).queued;
    const send = (method: 'midi.in' | 'midi.usb.in', bytes: number[], extra: Record<string, unknown> = {}) =>
      rpc<{ queued: number }>(rt.session, method, { bytes: hex(bytes), ...extra });
    const write = (address: number, bytes: string) => rpc(rt.session, 'mem.cf.write', { addr: address, hex: bytes });
    const writeWord = (address: number, value: number) => write(address, value.toString(16).padStart(8, '0'));
    /** The counter of the leaf at `leaf`: the absolute address in its first instruction (`addq.l #1,(count).l`). */
    const counterAt = async (leaf: number) => {
      expect((await peek(leaf)) >>> 16, 'the leaf starts with addq.l #1,(abs).l').toBe(0x52b9);
      return ((await peek(leaf)) << 16 >>> 0) + ((await peek(leaf + 4)) >>> 16);
    };

    /** The 6 bytes at an even address, as hex. */
    const instruction = async (address: number) => {
      const words = [await peek(address & ~3), await peek((address & ~3) + 4)].map((w) => w.toString(16).padStart(8, '0')).join('');
      return words.slice((address % 4) * 2, (address % 4) * 2 + 12);
    };

    const probe = async () => {
      const lea = LEA[dev()];
      await armTrace(rt.session, {
        taskPtr: at('cf.rtos.value.current_tcb'),
        keep: 2_000_000,
        probes: [
          { pc: lea + LOAD_A, label: 'load-din', words: [wordAt()] },
          { pc: lea + LOAD_B, label: 'load-usb', words: [wordAt()] },
          { pc: stock(), label: 'stock', words: [wordAt()], stack: 1 },
          { pc: CACHE_WRITE[dev()], label: 'set', stack: 5 },
        ],
      });
    };

    /** Step the paused emulator until `done`: the waits of this file end on a count of guest events, and only stepping moves the guest. */
    const stepUntil = async (done: () => Promise<boolean>, message: string, limit = 4_000, instructions = 400_000) => {
      for (let i = 0; i < limit; i++) {
        if (await done()) return;
        await rt.session.client.step(instructions);
      }
      throw new Error(message);
    };
    const hitsOf = async (label: string) => (await rt.session.client.pcProbeReport()).probes.find((p) => p.label === label)!.count;

    const drained = () => stepUntil(async () => (await queued('midi.in')) + (await queued('midi.usb.in')) === 0, 'the MIDI queues did not drain');

    /** Step until the stock handler ran `n` times since the probe was armed (the delivery event). */
    const delivered = (n: number) => stepUntil(async () => (await hitsOf('stock')) >= n, `fewer than ${n} control changes reached the stock handler`, 100);
    /** The queues are empty and the MIDI task has had 2 M instructions since: whatever was not delivered by now was lost. */
    const settled = async () => {
      await drained();
      await rt.session.client.step(2_000_000);
    };

    /** The checks of one stretch of hits against what was sent: throws on the first fault. `allowed` are the word values a dispatch may see. */
    const check = (hits: TraceHit[], sent: { din: number[]; usb: number[] }, allowed: number[], before_: Owed = NOTHING_OWED) => {
      const lea = LEA[dev()];
      for (const hit of hits.filter((x) => x.label.startsWith('load')))
        expect(allowed, `word at a dispatch (icount ${hit.icount})`).toContain(hit.words[0]);
      let last: TraceHit | undefined;
      let through = 0;
      const entries = { 'load-din': 0, 'load-usb': 0 } as Record<string, number>;
      for (const hit of hits) {
        if (hit.label.startsWith('load')) last = hit;
        if (hit.label !== 'stock') continue;
        expect(hit.words[0], 'no swap between the load of the word and the stock handler').toBe(last!.words[0]);
        // the DIN dispatch calls the word from the MIDI task itself; the USB one from the resident core's receive tail (core/platform
        // displaces `movea.l (table,D1*4),A0; jsr (A0)` there): either way the return address is never in a card-loaded module
        if (last!.label === 'load-din') expect(hit.stack[0], 'the leaf left nothing on the stack').toBe(lea + LOAD_A + 6);
        else {
          usbReturn ??= hit.stack[0]!;
          expect(hit.stack[0], 'the leaf left nothing on the stack').toBe(usbReturn);
        }
        expect(hit.task, 'the stock handler runs in the task that loaded the word').toBe(last!.task);
        if (hit.words[0] !== stock()) through++;
        entries[last!.label] = entries[last!.label]! + 1;
      }
      // the parameter that the CC sets: the code most written among the hits (a module load or unload writes other codes of the same tracks too)
      const codes = new Map<number, number>();
      for (const x of hits) if (x.label === 'set') codes.set(x.stack[3]!, (codes.get(x.stack[3]!) ?? 0) + 1);
      const code = [...codes].toSorted((a, b) => b[1] - a[1])[0]?.[0];
      const sets = hits.filter((x) => x.label === 'set' && x.stack[3] === code);
      let unwritten = 0;
      let rewritten = 0;
      const lost = ([[0, sent.din, entries['load-din']!, before_.din], [1, sent.usb, entries['load-usb']!, before_.usb]] as const).map(([track, now, reached, owed]) => {
        // a DIN message can arrive one stretch late (it waits in the firmware's receive path until more bytes come), so the last
        // values of the stretch before count as sent here too, and only the total may not exceed what was sent
        const want = [...owed.tail, ...now];
        // the values written for the knob. A module unload or load writes values of its own between them (with the stock word too),
        // so the writes are matched in order against the sent values and the rest are counted; the quiet check requires none
        const got = sets.filter((x) => x.stack[2] === track).map((x) => (x.stack[4]! & 0xffff) >>> 8);
        // each write takes the next equal sent value within the next 40 (the values repeat every 128)
        let from = 0;
        let matched = 0;
        for (const v of got) {
          const j = want.indexOf(v, from);
          if (j < 0 || j - from >= 40) continue;
          matched++;
          from = j + 1;
        }
        rewritten += got.length - matched;
        expect(reached, `no control change reaches the stock handler twice (track ${track + 1})`).toBeLessThanOrEqual(now.length + owed.count);
        // reached the stock handler, but stock wrote no value for this parameter (the control run shows the same with the stock word)
        unwritten += reached - matched;
        return now.length - reached;
      });
      return { through, lostDin: lost[0]!, lostUsb: lost[1]!, unwritten, rewritten };
    };

    /** What the stretches so far have sent and not delivered, and the last values sent: what may still arrive. */
    const owe = (before_: Owed, sent: { din: number[]; usb: number[] }, result: { lostDin: number; lostUsb: number }): Owed => ({
      din: { tail: [...before_.din.tail, ...sent.din].slice(-16), count: before_.din.count + result.lostDin },
      usb: { tail: [...before_.usb.tail, ...sent.usb].slice(-16), count: before_.usb.count + result.lostUsb },
    });

    const load = async (withService = true) => {
      const ids = ['digikit/debug', ...(withService ? [USER] : []), OTHER];
      rt = await h.load(withService ? 'midi-word' : 'midi-word-control', { modules: [...ids, cardPortTestFile(h.device)], selection: ids.map((id) => moduleStorePath(h.device, id)) });
      expect((await bootInfo(rt.session, h.plan)).results.slice(0, ids.length), 'the debug module, the client and the other module load').toEqual(ids.map(() => 0));
      // let the boot's own work end: a DIN stream in the first moments after a load loses bytes, with and without the leaf (finding 249)
      await rt.session.client.step(400_000_000);
      await drained();
    };

    /**
     * `cycles` cycles of jobs under both streams. With the service, every cycle reloads it; without (the control: the word is stock and is never written), the same streams and the
     * same unloads and loads of the other module run. Returns the totals.
     */
    const run = async (withService: boolean, cycles: number, first = 0) => {
      let dinNext = 0;
      let usbNext = 0;
      const seen = { cycles: 0, din: 0, usb: 0, lostDin: 0, lostUsb: 0, unwritten: 0, rewritten: 0, lossyCycles: {} as Record<string, number>, stockAtDispatch: 0, throughLeaf: 0, leafMoves: 0, jobs: 0 };
      const leaves = new Set<number>();
      let owed = NOTHING_OWED;
      for (let i = 0; i < cycles; i++) {
        const before = await peek(wordAt());
        expect(before === stock(), 'the word is stock exactly without the service').toBe(!withService);
        await probe();
        const sent = { din: [] as number[], usb: [] as number[] };
        const din = (n: number) => {
          const bytes: number[] = [];
          for (let k = 0; k < n; k++) {
            const v = dinNext++ % 128;
            sent.din.push(v);
            bytes.push(...cc(1, v));
          }
          return send('midi.in', bytes, { period: WIRE_PERIOD });
        };
        const usb = (n: number) => {
          const bytes: number[] = [];
          for (let k = 0; k < n; k++) {
            const v = usbNext++ % 128;
            sent.usb.push(v);
            bytes.push(...cc(2, v));
          }
          // whole messages per call of the receive callback (63 = 21 control changes), one call a full-speed frame
          return send('midi.usb.in', bytes, { chunk: 63 });
        };
        // the DIN stream runs at the wire rate across the whole cycle; the phase of the job against it moves with the cycle number
        await din(150);
        await rt.session.client.step(20_000 + (((first + i) * 7919) % 400_000));
        // cycle 0 is the baseline: the same streams with no job
        const moves = (['none', 'user', 'other'] as const)[(first + i) % 3]!;
        const job = i === 0 ? 'none' : !withService && moves === 'user' ? 'other' : moves;
        await h.usb(rt, async (dk) => {
          if (job !== 'none') {
            const path = moduleStorePath(h.device, job === 'user' ? USER : OTHER);
            await dk.unload(path);
            await usb(96);
            expect(await finished(dk), `unload ${job}`).toMatchObject({ result: 0, unloaded: true });
            await din(60);
            await dk.load(path);
            await usb(96);
            expect(await finished(dk), `load ${job}`).toMatchObject({ result: 0 });
            seen.jobs += 2;
          }
          await din(60);
          if (withService && i > 0) {
            await dk.reload(servicePath(SERVICE));
            await usb(96);
            expect(await finished(dk), 'reload of the service').toEqual(expect.objectContaining({ result: 0, unloaded: true }));
            seen.jobs++;
          } else await usb(96);
        });
        await settled();
        const after = await peek(wordAt());
        expect(after === stock(), 'the word is stock exactly without the service').toBe(!withService);
        leaves.add(after);
        if (after !== before) seen.leafMoves++;
        const trace = await readTrace(rt.session);
        const result = check(trace.hits, sent, [before, stock(), after], owed);
        owed = owe(owed, sent, result);
        expect(await instruction(usbReturn! - 6), 'the USB dispatch is the displaced `movea.l (0,A2,D1*4),A0; jsr (A0)`').toBe('20721c004e90');
        seen.cycles++;
        seen.din += sent.din.length;
        seen.usb += sent.usb.length;
        seen.lostDin += result.lostDin;
        seen.lostUsb += result.lostUsb;
        seen.unwritten += result.unwritten;
        seen.rewritten += result.rewritten;
        if (result.lostDin > 0 || result.lostUsb > 0) seen.lossyCycles[job] = (seen.lossyCycles[job] ?? 0) + 1;
        seen.throughLeaf += result.through;
        seen.stockAtDispatch += trace.hits.filter((x) => x.label.startsWith('load') && x.words[0] === stock()).length;
        if (withService) {
          // counter agreement while the service is up and the stream is quiet
          const counter = await counterAt(after);
          const c0 = await peek(counter);
          await probe();
          // over USB, which lost nothing in any run (DIN can lose a message with the stock word too)
          const q = [...Array(8)].map(() => usbNext++ % 128);
          await send('midi.usb.in', q.flatMap((v) => cc(2, v)), { chunk: 63 });
          await delivered(q.length);
          await settled();
          const quiet = check((await readTrace(rt.session)).hits, { din: [], usb: q }, [after], owed);
          owed = owe(owed, { din: [], usb: q }, quiet);
          expect(quiet, 'quiet: all delivered through the leaf').toEqual({ through: q.length, lostDin: 0, lostUsb: 0, unwritten: 0, rewritten: 0 });
          expect((await peek(counter)) - c0, 'the leaf counts every control change').toBe(q.length);
        }
        if ((i + 1) % 10 === 0 || i + 1 === cycles) {
          await rt.session.expectNoFault(`cycle ${i + 1}`);
          console.log(`midi-word ${dev()} ${withService ? 'service' : 'control'} ${JSON.stringify({ ...seen, leaves: leaves.size })}`);
        }
      }
      await rt.session.expectNoFault('cycles');
      return seen;
    };

    const total = Number(process.env.MIDI_WORD_CYCLES ?? 0);
    const cyclesOf = () => total || CYCLES[h.device as 'dt2' | 'dn2' | 'st'];
    for (let block = 0; block < Math.ceil((total || CYCLES[h.device as 'dt2' | 'dn2' | 'st']) / BLOCK); block++) {
      test(`block ${block + 1}: reload and unload cycles under a DIN and USB control change stream lose nothing to the swap and never see a freed address`, async () => {
        await load();
        const seen = await run(true, Math.min(BLOCK, cyclesOf() - block * BLOCK), block * BLOCK);
        expect(seen.lostUsb, 'USB control changes lost').toBe(0);
      });
    }

    test('control: the same streams and module jobs with the stock word, for the losses that are not the swap', async () => {
      await load(false);
      const seen = await run(false, total || CONTROL[h.device as 'dt2' | 'dn2' | 'st']);
      expect(seen.lostUsb, 'USB control changes lost').toBe(0);
    });

    const finished = async (dk: Parameters<Parameters<typeof h.usb>[1]>[0]) => {
      for (;;) {
        const s = await dk.reloadState();
        if (s.phase === 2) return s;
      }
    };

    /** Step one instruction at a time until the probed PC `label` has been passed `n` times: the instruction at it has just run. */
    const stepPast = async (label: string, n: number) => {
      for (let k = 0; k < 200_000; k++) {
        const report = await rt.session.client.pcProbeReport();
        if (report.probes.find((p) => p.label === label)!.count >= n) return;
        await rt.session.client.step(1);
      }
      throw new Error(`the MIDI task did not reach ${label}`);
    };

    test('a swap forced at each instruction between the load of the word and the stock handler, and a freed leaf there is caught', async () => {
      await load();
      const lea = LEA[dev()];
      const leaf = await peek(wordAt());
      const counter = await counterAt(leaf);
      const code = [await peek(leaf), await peek(leaf + 4), await peek(leaf + 8)].map((w) => w.toString(16).padStart(8, '0')).join('');
      // where the USB dispatch loads the word: the tail of the resident core, found from a return address of the stock handler
      await armTrace(rt.session, { taskPtr: at('cf.rtos.value.current_tcb'), keep: 8, probes: [{ pc: stock(), label: 'stock', stack: 1 }] });
      await send('midi.usb.in', cc(2, 1));
      await delivered(1);
      const usbTail = (await readTrace(rt.session)).hits[0]!.stack[0]! - 6;
      expect(usbTail % 2).toBe(0);
      expect(await instruction(usbTail), 'the displaced `movea.l (0,A2,D1*4),A0; jsr (A0)`').toBe('20721c004e90');
      expect(await instruction(lea + LOAD_A), 'the DIN dispatch `movea.l (0,A2,D0*4),A0; jsr (A0)`').toBe('20720c004e90');
      const din = { method: 'midi.in' as const, channel: 1, track: 0, load: lea + LOAD_A, extra: { period: WIRE_PERIOD } };
      const usb = { method: 'midi.usb.in' as const, channel: 2, track: 1, load: usbTail, extra: {} };
      const window = [din, usb].flatMap((source) => [
        { source, name: `${source.method}: after the load, before the jsr`, pc: source.load, needsLeaf: true },
        { source, name: `${source.method}: at the leaf, before the count`, pc: source.load + 4, needsLeaf: true },
        { source, name: `${source.method}: after the count, before the jmp`, pc: leaf, needsLeaf: true },
        { source, name: `${source.method}: in the stock handler, after the jmp`, pc: stock(), needsLeaf: false },
      ]);
      for (const [n, point] of window.entries()) {
        for (const fill of [false, true]) {
          await drained();
          const c0 = await peek(counter);
          await armTrace(rt.session, {
            taskPtr: at('cf.rtos.value.current_tcb'),
            keep: 64,
            probes: [
              { pc: point.pc, label: 'point' },
              ...(point.pc === stock() ? [] : [{ pc: stock(), label: 'stock', stack: 1 }]),
              { pc: CACHE_WRITE[dev()], label: 'set', stack: 5 },
            ],
          });
          const value = 10 + n * 2 + Number(fill);
          await send(point.source.method, cc(point.source.channel, value), point.source.extra);
          if (point.source.method === 'midi.in') await rt.session.client.step(WIRE_PERIOD * 2);
          await stepPast('point', 1);
          // the worst swap: the stock word is written now, and with `fill` the leaf's memory is reused at once
          await writeWord(wordAt(), stock());
          if (fill) await write(leaf, FREED_FILL);
          await rt.session.client.step(400_000);
          await drained();
          const trace = await readTrace(rt.session);
          const got = trace.hits.filter((x) => x.label === 'set' && x.stack[2] === point.source.track).map((x) => (x.stack[4]! & 0xffff) >>> 8);
          const counted = (await peek(counter)) - c0;
          if (fill) await write(leaf, code);
          await writeWord(wordAt(), leaf);
          const lost = fill && point.needsLeaf;
          console.log(`midi-word ${dev()} forced "${point.name}" freed=${fill}: delivered ${JSON.stringify(got)}, counted ${counted}`);
          expect(got, `${point.name}, leaf freed=${fill}`).toEqual(lost ? [] : [value]);
          await rt.session.expectNoFault(point.name);
        }
      }
    });

    test('negative control: a word left at a wrong address is reported by the checks', async () => {
      await load();
      const leaf = await peek(wordAt());
      await probe();
      // entry 0 of the table is the firmware's `rts` stub: a leaf that returns without the stock handler, as a freed and reused leaf would
      const wrong = await peek(wordAt() - 0x2c);
      await writeWord(wordAt(), wrong);
      await send('midi.in', cc(1, 33), { period: WIRE_PERIOD });
      await rt.session.client.step(WIRE_PERIOD * 4);
      await drained();
      const { hits } = await readTrace(rt.session);
      expect(() => check(hits, { din: [33], usb: [] }, [leaf, stock()])).toThrow(/word at a dispatch/);
      expect(check(hits, { din: [33], usb: [] }, [leaf, stock(), wrong]), 'and the message it swallowed is counted').toMatchObject({ lostDin: 1 });
      await writeWord(wordAt(), leaf);
    });

    test.runIf(h.device === 'dt2')('a playing sequencer keeps its step timing under the stream with the leaf in place, and a reload while it plays is reported', async () => {
      const report: Record<string, unknown> = {};
      for (const withLeaf of [false, true]) {
        const ids = ['digikit/debug', ...(withLeaf ? [USER] : []), OTHER];
        rt = await h.load(withLeaf ? 'midi-word-time' : 'midi-word-time-stock', { modules: [...ids, cardPortTestFile(h.device)], selection: ids.map((id) => moduleStorePath(h.device, id)) });
        expect((await peek(wordAt())) === stock(), 'the word is stock without the service').toBe(!withLeaf);
        await armTrace(rt.session, { taskPtr: at('cf.rtos.value.current_tcb'), keep: 200_000, probes: [{ pc: at('cf.sequencer.site.isr_build_trig_call'), label: 'trig' }, { pc: stock(), label: 'stock' }] });
        const trigs = () => hitsOf('trig');
        // the builder call runs for every track at every step, so an empty pattern shows the step timing
        await rt.ui.tap('PLAY', { until: { state: trigs, done: (n: number) => n >= 32, what: 'the sequencer steps' } });
        const values = [...Array(12_000)].map((_, k) => k % 128);
        await send('midi.in', values.flatMap((v) => cc(1, v)), { period: WIRE_PERIOD });
        await stepUntil(async () => (await trigs()) >= STEPS * 17, `the pattern did not reach ${STEPS * 17} trig calls (leaf ${withLeaf})`, 400, 8_000_000).catch(async (e: Error) => {
          const st = await rt.session.client.status();
          throw new Error(`${e.message}: ${await trigs()} calls, ${await hitsOf('stock')} control changes, pc ${st.cf.pc.toString(16)} ${st.cf.phase} ${st.cf.error}, queued ${await queued('midi.in')}, faults ${JSON.stringify(await rt.session.faults())}`);
        });
        const trace = await readTrace(rt.session);
        // the call runs once per track and step: the first call of each step is the one that follows the longest pause
        const calls = trace.hits.filter((x) => x.label === 'trig').map((x) => x.icount);
        const starts = calls.filter((t, k) => k > 0 && t - calls[k - 1]! > 1_000_000).slice(0, STEPS);
        const gaps = starts.slice(1).map((t, k) => t - starts[k]!).toSorted((a, b) => a - b);
        const median = gaps[gaps.length >> 1]!;
        report[withLeaf ? 'leaf' : 'stock'] = { gaps: gaps.length, median, min: gaps[0], max: gaps.at(-1), ccs: trace.counts.stock };
        if (withLeaf) {
          const count = await trigs();
          const end = await h.usb(rt, (dk) => dk.reloadAndWait(servicePath(SERVICE)));
          await stepUntil(async () => (await trigs()) >= count + 64, 'the pattern stopped after the reload', 100, 8_000_000).catch((e: Error) => console.log(`midi-word ${dev()} ${e.message}`));
          report.reloadWhilePlaying = { ...end, trigsBefore: count, trigsAfter: await trigs(), word: (await peek(wordAt())).toString(16) };
        }
        await rt.session.expectNoFault('timing');
        console.log(`midi-word ${dev()} timing so far: ${JSON.stringify(report)}`);
      }
      console.log(`midi-word ${dev()} trig intervals in ColdFire instructions: ${JSON.stringify(report)}`);
    });
  },
);
