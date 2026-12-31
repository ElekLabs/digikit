import { expect, test } from 'vitest';
import { liveArtifacts } from '@digi/regression/runtime/artifacts.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { type CardRig } from '@digi/regression/runtime/card-rig-api.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { selectDynamicMachine } from '@digi/regression/runtime/flows/dynamic-machine.ts';
import { panelKeys } from '@digi/regression/runtime/flows/panel-keys.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { soundWord, storedKnobWord } from '@digi/regression/runtime/machine-list.ts';
import { sendCc } from '@digi/regression/runtime/midi.ts';
import { stepLocks } from '@digi/regression/runtime/pattern-locks.ts';
import { servicePath } from '@digi/regression/runtime/service-files.ts';
import { pollUntil } from '@digi/test-support';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { ask, live, WITHIN } from './midi-user.ts';

// The midi service over the firmware: a control change sets a knob by way of the firmware's per-knob function, in its MIDI task. test/midi-user makes the calls.

/** A stock knob of the sound that each device sets with a CC and an NRPN of its own: that CC and NRPN, the code of the knob and its place in the sound. */
const STOCK = {
  dt2: { cc: 74, code: 36, place: 36, nrpn: [1, 20] },
  dn2: { cc: 86, code: 64, place: 83, nrpn: [1, 32] },
  st: { cc: 80, code: 74, place: 41, nrpn: [1, 25] },
} as const;
/** The mapped range of that knob, unlike what the CC gives the knob without a mapping. */
const FROM = 10;
const TO = 20;
/** The kinds of `dk_midi_mapping::source` and `::target`, and `dk_midi_row::state`. */
const SOURCE_CC = 1;
const SOURCE_NRPN = 2;
const TARGET = { stock: 1, module: 2 } as const;
/** An NRPN number the firmware gives no meaning. */
const MAPPED_NRPN = [100, 1] as const;
/** A CC number the firmware gives no meaning, for the knob of the module. */
const MODULE_CC = 20;
/** The request of the fixture that saves a mapping on channel 1 and track 1. */
function record(m: { source: number; number: number; target: number; from: number; to: number; code: number }) {
  const body = Buffer.alloc(17);
  body.write('s');
  body.writeUInt16BE(m.number, 1);
  body.set([m.source << 4, m.target << 5, m.from, m.to], 3);
  body.writeUInt16BE(m.code, 7);
  return body;
}

/** The NRPN `msb`, `lsb` with the data `value` on channel 1. */
async function sendNrpn(rt: TestRuntime, [msb, lsb]: readonly [number, number], value: number) {
  await sendCc(rt, 1, 99, msb);
  await sendCc(rt, 1, 98, lsb);
  await sendCc(rt, 1, 6, value);
}

cardRigs(
  'a control change sets a knob',
  { devices: ['dt2', 'dn2', 'st'], dsp: 'link', symbols: CARD_SYMBOLS, initial: () => ({}), project: true, uploads: true, relaxFs: true, stallMs: 2000 },
  (run: CardRig) => {
    const device = () => run.device;
    const spec = (more: string[] = []) => {
      const modules = ['digikit/debug', 'test/midi-user', ...more];
      return { modules, selection: modules.map((id) => run.mod(id).name), stableBlocks: 300 };
    };

    const save = async (rt: TestRuntime, m: { cc: number; target: 'stock' | 'module'; from: number; to: number; code?: number }) => {
      const body = Buffer.alloc(17);
      body.write('s');
      body.writeUInt16BE(m.cc, 1);
      // channel 1, track 1
      body.set([SOURCE_CC << 4, TARGET[m.target] << 5, m.from, m.to], 3);
      body.writeUInt16BE(m.code ?? 0, 7);
      const saved = await ask(run, rt, body);
      expect(saved.result, 'the slot of the saved mapping').toBeGreaterThanOrEqual(0);
      return saved.result;
    };

    const knob = (rt: TestRuntime) => soundWord(rt, device(), 1, STOCK[device()].place);
    const becomes = (rt: TestRuntime, read: () => Promise<number>, value: number, what: string) =>
      pollUntil(rt.clock, read, (w) => w === value, { ...WITHIN, message: () => what });

    /** RECORD held, PLAY. */
    const liveRecord = async (rt: TestRuntime) => {
      const rec = rt.session.key('RECORD');
      await rt.session.client.inputButton(rec, true);
      await panelKeys(rt).tap('PLAY');
      await rt.session.client.inputButton(rec, false);
    };

    // one boot for the whole of the stock knob: the boots are what the run costs
    test('a CC over USB sets the stock knob in the range of its mapping: with FUNC held, as a step lock in live recording, under a reload of the service and after a restart', async () => {
      let rt: TestRuntime = await run.load('midi-stock', spec());
      const { cc, code, place } = STOCK[device()];
      const slot = await save(rt, { cc, target: 'stock', from: FROM, to: TO, code });
      await live(run, rt, slot);
      // without the mapping the firmware would set 127: the message does not reach its handler
      await sendCc(rt, 1, cc, 127);
      await becomes(rt, () => knob(rt), TO << 8, 'the top of the range');
      await sendCc(rt, 1, cc, 0);
      await becomes(rt, () => knob(rt), FROM << 8, 'the bottom of the range');

      // an NRPN of its own sets the knob; the knob's own NRPN, which no mapping uses, reaches the firmware whole
      const nrpn = await ask(run, rt, record({ source: SOURCE_NRPN, number: MAPPED_NRPN[0] << 7 | MAPPED_NRPN[1], target: TARGET.stock, from: FROM, to: TO, code }));
      await live(run, rt, nrpn.result);
      await sendNrpn(rt, MAPPED_NRPN, 127);
      await becomes(rt, () => knob(rt), TO << 8, 'the mapped NRPN');
      await sendNrpn(rt, STOCK[device()].nrpn, 90);
      await becomes(rt, () => knob(rt), 90 << 8, 'the NRPN of the firmware');
      await sendNrpn(rt, MAPPED_NRPN, 0);
      await becomes(rt, () => knob(rt), FROM << 8, 'the mapped NRPN again');
      await rt.session.client.inputButton(rt.session.key('FUNC'), true);
      await sendCc(rt, 1, cc, 127);
      await becomes(rt, () => knob(rt), TO << 8, 'set while FUNC is held');
      await rt.session.client.inputButton(rt.session.key('FUNC'), false);
      await sendCc(rt, 1, cc, 0);
      await becomes(rt, () => knob(rt), FROM << 8, 'the bottom again');

      // the Syntakt keeps no lock lanes to read
      const locks = async () => (device() === 'st' ? [] : stepLocks(rt, device(), 0, place));
      const locked = device() === 'st' ? [] : [TO << 8];
      expect(await locks(), 'no step has a lock before').toEqual([]);
      await liveRecord(rt);
      await sendCc(rt, 1, cc, 127);
      await becomes(rt, () => knob(rt), TO << 8, 'set in live recording');
      expect([...new Set((await locks()).map((l) => l.value))], 'the step holds the value').toEqual(locked);
      await panelKeys(rt).tap('STOP');

      // 21 control changes a chunk, queued faster than the firmware takes them: the reload runs under the stream
      const stream = () => rpc(rt.session, 'midi.usb.in', { bytes: Array.from({ length: 96 }, (_, v) => `b0${cc.toString(16).padStart(2, '0')}${(v % 128).toString(16).padStart(2, '0')}`).join(''), chunk: 63 });
      await run.usb(rt, async (dk) => {
        for (let i = 0; i < 3; i++) {
          await stream();
          await dk.reload(servicePath('midi'));
          await stream();
          const done = await pollUntil(rt.clock, () => dk.reloadState(), (s) => s.phase === 2, { withinMs: 60_000, intervalMs: 20, message: 'the reload did not end' });
          expect(done, 'reload of the service').toEqual(expect.objectContaining({ result: 0, unloaded: true }));
        }
      });
      await live(run, rt, slot);
      await sendCc(rt, 1, cc, 0);
      await becomes(rt, () => knob(rt), FROM << 8, 'the mapping works after the reloads');
      await rt.session.expectNoFault('reload');

      rt = await run.restart(rt);
      await live(run, rt, slot);
      await sendCc(rt, 1, cc, 127);
      await becomes(rt, () => knob(rt), TO << 8, 'the mapping is there after the restart');
      expect((await ask(run, rt, Buffer.from('d'))).result, 'the row that `live` listed is deleted').toBe(0);
      await sendCc(rt, 1, cc, 127);
      await becomes(rt, () => knob(rt), 127 << 8, 'without the mapping the firmware takes the message');
      await rt.session.expectNoFault('stock knob');
    });

    // the peer-CPU device has no parameter rows for modules
    test.runIf(run.device === 'dt2')('a CC sets the knob of a module, which is let go when the module goes and found again when it comes back', async () => {
      const rt = await run.load('midi-module', spec(['test/sine']));
      await selectDynamicMachine(rt, liveArtifacts(rt.session, 'midi-module'));
      const slot = await save(rt, { cc: MODULE_CC, target: 'module', from: FROM, to: 100 });
      await live(run, rt, slot);
      const position = deviceProfile(device()).adapter!.machine!.param_slots![0]!;
      const level = () => storedKnobWord(rt, device(), 1, position);
      await sendCc(rt, 1, MODULE_CC, 127);
      await becomes(rt, level, 100 << 8, 'the knob of the module');

      const path = run.mod('test/sine').name;
      const job = (change: (dk: Parameters<Parameters<typeof run.usb>[1]>[0]) => Promise<unknown>) =>
        run.usb(rt, async (dk) => {
          await change(dk);
          await pollUntil(rt.clock, () => dk.reloadState(), (s) => s.phase === 2, { withinMs: 60_000, intervalMs: 20, message: 'the job did not end' });
        });
      await job((dk) => dk.unload(path));
      await live(run, rt, slot, false);
      // its row is gone: the message goes to the firmware, and nothing faults
      await sendCc(rt, 1, MODULE_CC, 0);
      await job((dk) => dk.load(path));
      await live(run, rt, slot);
      await rt.session.expectNoFault('module knob');
    });
  },
);
