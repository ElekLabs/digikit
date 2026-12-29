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
import { cardPortTestFile } from '@digi/regression/runtime/service-files.ts';
import { armTrace, readTrace } from '@digi/regression/runtime/pc-trace.ts';
import { soundWord } from '@digi/regression/runtime/machine-list.ts';
import { stepLocks } from '@digi/regression/runtime/pattern-locks.ts';
import { panelKeys } from '@digi/regression/runtime/flows/panel-keys.ts';

/**
 * Probe (finding 246, "Rewriting a message"): the leaf of the fixture rewrites a control change and lets the stock handler do the rest. CC 20 on channel 1 becomes the filter frequency
 * of another track, on that track's channel, with the value in 20..110. Read: the word of the track's sound object, the write of the live parameter cache, the step lock of live
 * recording, and the instructions from the dispatch to the stock handler. The leaf is 12 bytes after the counting leaf; the test points the status table word at it.
 */
const LEA = { dt2: 0x4011f0f6, dn2: 0x40120a6a, st: 0x40103e72 } as const;
const LOAD_A = 0x82;
const CACHE_WRITE = { dt2: 0x400f3888, dn2: 0x400f5264, st: 0x400c03f4 } as const;
/** The words of SETTINGS > MIDI CONFIG, proven from the menu's code (finding 246): the data block of the settings plus 0x58 (auto channel), 0x5c (track channels), 0xd8 or 0xc8 (receive CC/NRPN). */
const SETTINGS = {
  dt2: { auto: 0x42936872, channels: 0x42936876, receive: 0x429368f2 },
  dn2: { auto: 0x42432ab9, channels: 0x42432abd, receive: 0x42432b39 },
  st: { auto: 0x41b9e2e8, channels: 0x41b9e2ec, receive: 0x41b9e358 },
} as const;
const FILTER = { dt2: 74, dn2: 16, st: 74 } as const;
const RESO = { dt2: 75, dn2: 17, st: 75 } as const;
const PERIOD = 42_240;
const LOW = 20;
const HIGH = 110;
const scaled = (v: number) => LOW + Math.floor((v * (HIGH - LOW) + 63) / 127);
const hex = (bytes: number[]) => bytes.map((b) => b.toString(16).padStart(2, '0')).join('');

interface Entry {
  status: number;
  number: number;
  track: number;
  to: number;
}

cardRigs(
  'a control change rewritten by the leaf',
  { dsp: 'link', devices: ['dt2', 'dn2', 'st'], roots: RT, symbols: CARD_SYMBOLS, initial: () => ({}), project: true, uploads: true, relaxFs: true },
  (h) => {
    let rt: TestRuntime;
    const dev = () => h.device as 'dt2' | 'dn2' | 'st';
    const at = (name: string) => portAnchorAddress(h.device, FIRMWARE[h.device], name);
    const wordAt = () => at('cf.midi.site.status_table') + 0x2c;
    const peek = (address: number) => word(rt.session, address);
    const write = (address: number, bytes: string) => rpc(rt.session, 'mem.cf.write', { addr: address, hex: bytes });
    const long = (address: number, value: number) => write(address, (value >>> 0).toString(16).padStart(8, '0'));
    const queued = async (method: 'midi.in' | 'midi.usb.in') => (await rpc<{ queued: number }>(rt.session, method, { bytes: '' })).queued;
    const settled = async () => {
      for (let i = 0; (await queued('midi.in')) + (await queued('midi.usb.in')) > 0; i++) {
        if (i > 4000) throw new Error('the MIDI queues did not drain');
        await rt.session.client.step(400_000);
      }
      await rt.session.client.step(3_000_000);
    };
    const send = async (port: 'din' | 'usb', bytes: number[]) => {
      await rpc(rt.session, port === 'din' ? 'midi.in' : 'midi.usb.in', port === 'din' ? { bytes: hex(bytes), period: PERIOD } : { bytes: hex(bytes) });
      if (port === 'din') await rt.session.client.step(PERIOD * (bytes.length + 2));
      await settled();
    };

    test('the rewritten message reaches the target track, and nothing else changes', async () => {
      const ids = ['digikit/debug', 'test/midi-word-user'];
      rt = await h.load('midi-rewrite', { modules: [...ids, cardPortTestFile(h.device)], selection: ids.map((id) => moduleStorePath(h.device, id)) });
      await rt.session.client.step(400_000_000);
      await settled();
      const d = dev();
      const settings = SETTINGS[d];
      const leaf = (await peek(wordAt())) + 12;
      expect((await peek(leaf)) >>> 16, 'the rewrite leaf starts with lea (abs).l,a1').toBe(0x43f9);
      const state = (((await peek(leaf)) << 16) >>> 0) + ((await peek(leaf + 4)) >>> 16);
      const channels = await Promise.all([0, 1, 2, 3, 4, 5, 6, 7].map((t) => peek(settings.channels + 4 * t)));
      const auto = await peek(settings.auto);
      console.log(`midi-rewrite ${d} channels ${JSON.stringify(channels)} auto ${auto} receive ${await peek(settings.receive)}`);
      expect(channels.slice(0, 4), 'the factory channels of tracks 1 to 4').toEqual([0, 1, 2, 3]);

      const armed = () =>
        armTrace(rt.session, {
          taskPtr: at('cf.rtos.value.current_tcb'),
          keep: 4000,
          probes: [
            { pc: LEA[d] + LOAD_A, label: 'load' },
            { pc: at('cf.midi.fn.cc_handler'), label: 'stock', stack: 4 },
            { pc: CACHE_WRITE[d], label: 'set', stack: 5 },
          ],
        });
      /** The writes of the live parameter cache since the arm: [track, code, value]. */
      const sets = async () => (await readTrace(rt.session)).hits.filter((x) => x.label === 'set').map((x) => [x.stack[2]!, x.stack[3]!, x.stack[4]! >>> 8 & 0xff] as const);
      const sound = (track: number) => Promise.all([...Array(160).keys()].map((i) => soundWord(rt, d, track + 1, i)));

      // the stock handler alone: the code and the sound word of the two knobs
      const find = async (cc: number) => {
        const before = await sound(0);
        await armed();
        await send('din', [0xb0, cc, 33]);
        await rt.session.client.step(40_000_000);
        const after = await sound(0);
        const written = await sets();
        const changed = after.flatMap((v, i) => (v !== before[i] ? [i] : []));
        console.log(`midi-rewrite ${d} stock CC ${cc}: writes ${JSON.stringify(written)} words ${JSON.stringify(changed.map((i) => [i, before[i], after[i]]))}`);
        expect(written.length, `stock CC ${cc}: one write`).toBe(1);
        if (cc === FILTER[d]) expect(after[changed[0]!], `stock CC ${cc}: the value is the high byte`).toBe(33 << 8);
        return { code: written[0]![1], index: changed[0]! };
      };
      const filter = await find(FILTER[d]);
      const reso = await find(RESO[d]);
      console.log(`midi-rewrite ${d} filter ${JSON.stringify(filter)} reso ${JSON.stringify(reso)}`);
      const knob = (track: number, k = filter) => soundWord(rt, d, track + 1, k.index);

      /** Step until the read is `want`: the sound's word follows the write of the cache later. */
      const until = async (read: () => Promise<number[]>, want: number[], what: string) => {
        let got = await read();
        let i = 0;
        for (; i < 100 && JSON.stringify(got) !== JSON.stringify(want); i++) {
          await rt.session.client.step(2_000_000);
          got = await read();
        }
        if (i > 0) console.log(`midi-rewrite ${d} ${what}: stored after ${i} more steps of 2 M instructions`);
        expect(got, what).toEqual(want);
      };
      const config = async (entries: Entry[], mode = 0, padTo = 0) => {
        const table = new Uint8Array(64 * 8);
        entries.forEach((e, i) => table.set([e.status, e.number, e.track, e.to, LOW, HIGH], 8 * (padTo ? 64 - entries.length + i : i)));
        for (let i = 0; i < 64 * 8; i += 64) await write(state + 28 + i, hex(Array.from(table.slice(i, i + 64))));
        await long(state, settings.channels);
        await long(state + 4, settings.auto);
        for (const off of [8, 12, 16]) await long(state + off, 0);
        await long(state + 24, mode);
      };
      const counts = async () => ({ mapped: await peek(state + 8), unmapped: await peek(state + 12), dropped: await peek(state + 16) });
      const T1: Entry = { status: 0xb0, number: 20, track: 0, to: FILTER[d] };
      const T3: Entry = { status: 0xb0, number: 21, track: 2, to: FILTER[d] };
      await config([T1, T3]);
      await long(wordAt(), leaf);

      // single messages, both ports; CC 20 to track 1 (channel 1), CC 21 to track 3 (channel 3)
      for (const port of ['din', 'usb'] as const) {
        for (const v of port === 'din' ? [0, 64, 127] : [1, 63, 126]) {
          await armed();
          await send(port, [0xb0, 20, v, 0xb0, 21, 127 - v]);
          expect(await sets(), `${port} value ${v}`).toEqual([[0, filter.code, scaled(v)], [2, filter.code, scaled(127 - v)]]);
          await until(async () => [await knob(0), await knob(2)], [scaled(v) << 8, scaled(127 - v) << 8], `${port} stored value`);
        }
      }
      // running status on DIN: mapped and unmapped mixed, each with its own number, in both ways of handing over the message
      for (const mode of [0, 1]) {
        await config([T1, T3], mode);
        await armed();
        await send('din', [0xb0, 20, 10, RESO[d], 11, 20, 12, 21, 13, RESO[d], 14, FILTER[d], 15, 21, 16, 20, 17, 0xb1, FILTER[d], 18, 0xb0, RESO[d], 20]);
        const pointers = (await readTrace(rt.session)).hits.filter((x) => x.label === 'stock').map((x) => x.stack[1]!.toString(16));
        console.log(`midi-rewrite ${d} running status mode ${mode} messages at ${JSON.stringify(pointers)}`);
        expect(await sets(), `running status, mode ${mode}`).toEqual([
          [0, filter.code, scaled(10)], [0, reso.code, 11], [0, filter.code, scaled(12)], [2, filter.code, scaled(13)], [0, reso.code, 14], [0, filter.code, 15],
          [2, filter.code, scaled(16)], [0, filter.code, scaled(17)], [1, filter.code, 18], [0, reso.code, 20],
        ]);
        expect(await counts(), `running status, mode ${mode}: counts`).toEqual({ mapped: 5, unmapped: 5, dropped: 0 });
      }
      await config([T1, T3]);

      // a track without a channel: the leaf consumes the message
      await long(settings.channels + 8, 0xffffffff);
      await armed();
      await send('din', [0xb0, 21, 90]);
      expect([await sets(), await counts()], 'no channel').toEqual([[], { mapped: 0, unmapped: 0, dropped: 1 }]);
      // the target's channel is the auto channel: stock would give the message to the active track, so the leaf consumes it
      await long(settings.channels + 8, auto);
      await send('din', [0xb0, 21, 90]);
      expect([await sets(), (await counts()).dropped], 'target on the auto channel').toEqual([[], 2]);
      await long(settings.channels + 8, 2);

      // the source channel is the auto channel: the flag of the dispatch says "auto", the leaf hands over the plain one
      await long(settings.auto, 0x0f);
      await config([{ ...T3, status: 0xbf, number: 20 }]);
      for (const port of ['din', 'usb'] as const) {
        await armed();
        await send(port, [0xbf, 20, 40]);
        const hits = (await readTrace(rt.session)).hits;
        expect([await sets(), hits.filter((x) => x.label === 'stock').map((x) => x.stack[3])], `${port}: source on the auto channel`).toEqual([[[2, filter.code, scaled(40)]], [port === 'din' ? 8 : 2]]);
      }
      await long(settings.auto, auto);
      await config([T1, T3]);

      // two tracks on one channel: both are set
      await long(settings.channels + 4, 0);
      await armed();
      await send('din', [0xb0, 20, 50]);
      expect(await sets(), 'two tracks on the channel').toEqual([[0, filter.code, scaled(50)], [1, filter.code, scaled(50)]]);
      await long(settings.channels + 4, 1);

      // receive CC/NRPN off: the leaf runs, stock ignores the message
      const receive = await peek(settings.receive);
      await long(settings.receive, 0);
      const mappedBefore = (await counts()).mapped;
      await armed();
      await send('din', [0xb0, 20, 60]);
      await send('usb', [0xb0, 20, 61]);
      expect([await sets(), (await counts()).mapped - mappedBefore], 'receive off').toEqual([[], 2]);
      await long(settings.receive, receive);

      // FUNC held
      await rt.session.client.inputButton(rt.session.key('FUNC'), true);
      await rt.session.client.step(5_000_000);
      await armed();
      await send('din', [0xb0, 20, 70]);
      const held = await sets();
      await rt.session.client.inputButton(rt.session.key('FUNC'), false);
      await rt.session.client.step(5_000_000);
      expect(held, 'FUNC held').toEqual([[0, filter.code, scaled(70)]]);
      await until(async () => [await knob(0)], [scaled(70) << 8], 'FUNC held stored value');

      // instructions from the dispatch's load of the word to the stock handler's first instruction
      const cost = async (bytes: number[]) => {
        const deltas: number[] = [];
        for (let k = 0; k < 24; k++) {
          await armed();
          await send('din', bytes);
          const hits = (await readTrace(rt.session)).hits;
          deltas.push(hits.find((x) => x.label === 'stock')!.icount - hits.find((x) => x.label === 'load')!.icount);
        }
        deltas.sort((a, b) => a - b);
        return { median: deltas[12]!, min: deltas[0]!, max: deltas.at(-1)! };
      };
      const full = [...Array(63).keys()].map((i) => ({ status: 0xb0, number: 100, track: 0, to: i }));
      await long(wordAt(), at('cf.midi.fn.cc_handler'));
      const stockCost = await cost([0xb0, RESO[d], 5]);
      await long(wordAt(), leaf);
      await config([...full, T1]);
      const unmapped = await cost([0xb0, RESO[d], 5]);
      const mappedLast = await cost([0xb0, 20, 5]);
      await config([T1, ...full]);
      const mappedFirst = await cost([0xb0, 20, 5]);
      await config([T1, T3], 1);
      console.log(`midi-rewrite ${d} instructions load to stock ${JSON.stringify({ stock: stockCost, unmapped, mappedLast, mappedFirst })}`);

      // live recording: the step lock holds the scaled value
      await config([T1, T3]);
      const locks = async () => (d === 'st' ? [] : [...(await stepLocks(rt, d, 0, filter.index)), ...(await stepLocks(rt, d, 2, filter.index))]);
      expect(await locks(), 'no lock before').toEqual([]);
      const rec = rt.session.key('RECORD');
      await rt.session.client.inputButton(rec, true);
      await panelKeys(rt).tap('PLAY');
      await rt.session.client.inputButton(rec, false);
      await rt.session.client.step(10_000_000);
      await armed();
      await send('din', [0xb0, 20, 80]);
      await send('din', [0xb0, 21, 90]);
      const live = await sets();
      const locked = await locks();
      console.log(`midi-rewrite ${d} live recording sets ${JSON.stringify(live)} locks ${JSON.stringify(locked)}`);
      if (d !== 'st') expect([...new Set(locked.map((l) => l.value))].toSorted((a, b) => a - b), 'the steps hold the scaled values').toEqual([scaled(80) << 8, scaled(90) << 8]);
      await panelKeys(rt).tap('STOP');

      await long(wordAt(), leaf - 12);
      await rt.session.expectNoFault('rewrite');
    });
  },
);
