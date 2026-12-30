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

// The midi service over the firmware: a control change sets a knob by way of the firmware's per-knob function, in its MIDI task. test/midi-user makes the calls.

/** A stock knob of the sound that each device sets with a CC of its own: that CC, the code of the knob and its place in the sound. */
const STOCK = {
  dt2: { cc: 74, code: 36, place: 36 },
  dn2: { cc: 86, code: 64, place: 83 },
  st: { cc: 80, code: 74, place: 41 },
} as const;
/** The mapped range of that knob, unlike what the CC gives the knob without a mapping. */
const FROM = 10;
const TO = 20;
/** The kinds of `dk_midi_mapping::source` and `::target`, and `dk_midi_row::state`. */
const SOURCE_CC = 1;
const TARGET = { stock: 1, module: 2 } as const;
const WORKS = 1;
const ANY_SLOT = 255;
/** A CC number the firmware gives no meaning, for the knob of the module. */
const MODULE_CC = 20;
const WITHIN = { withinMs: 4000, intervalMs: 20 } as const;

interface Listed {
  done: boolean;
  result: number;
  slot: number;
  state: number;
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

    /** One request of the fixture, served in the UI task; the answer it then holds. */
    const ask = (rt: TestRuntime, body: Buffer): Promise<Listed> =>
      run.usb(rt, async (dk) => {
        const read = async (): Promise<Listed> => {
          const b = Buffer.from((await dk.request(0x0e, Buffer.from('q'))).body);
          return { done: b[0] === 1, result: b.readInt32BE(1), slot: b[25]!, state: b[26]! };
        };
        expect((await dk.request(0x0e, body)).status, 'the request is stored').toBe(0);
        return pollUntil(rt.clock, read, (r) => r.done, { ...WITHIN, message: 'the fixture did not serve the request in the UI task' });
      });

    const save = async (rt: TestRuntime, m: { cc: number; target: 'stock' | 'module'; from: number; to: number; code?: number }) => {
      const body = Buffer.alloc(18);
      body.write('s');
      body.writeUInt16BE(m.cc, 1);
      // channel 1, track 1
      body.set([SOURCE_CC << 4, TARGET[m.target] << 5, m.from, m.to], 3);
      body.writeUInt16BE(m.code ?? 0, 7);
      body[17] = ANY_SLOT;
      const saved = await ask(rt, body);
      expect(saved.result, 'the slot of the saved mapping').toBeGreaterThanOrEqual(0);
      return saved.result;
    };

    /** Wait until the mapping in `slot` has its knob (or has it no more): the service's own word for it. */
    const live = (rt: TestRuntime, slot: number, want = true) =>
      pollUntil(
        rt.clock,
        () => ask(rt, Buffer.from(['l'.charCodeAt(0), slot])),
        (m) => m.result === 1 && m.slot === slot && (m.state === WORKS) === want,
        { ...WITHIN, message: () => `the knob of mapping ${slot} ${want ? 'is there' : 'is gone'}` },
      );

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
      await live(rt, slot);
      // without the mapping the firmware would set 127: the message does not reach its handler
      await sendCc(rt, 1, cc, 127);
      await becomes(rt, () => knob(rt), TO << 8, 'the top of the range');
      await sendCc(rt, 1, cc, 0);
      await becomes(rt, () => knob(rt), FROM << 8, 'the bottom of the range');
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
      await live(rt, slot);
      await sendCc(rt, 1, cc, 0);
      await becomes(rt, () => knob(rt), FROM << 8, 'the mapping works after the reloads');
      await rt.session.expectNoFault('reload');

      rt = await run.restart(rt);
      await live(rt, slot);
      await sendCc(rt, 1, cc, 127);
      await becomes(rt, () => knob(rt), TO << 8, 'the mapping is there after the restart');
      expect((await ask(rt, Buffer.from(['d'.charCodeAt(0), slot]))).result, 'deleted').toBe(0);
      await sendCc(rt, 1, cc, 127);
      await becomes(rt, () => knob(rt), 127 << 8, 'without the mapping the firmware takes the message');
      await rt.session.expectNoFault('stock knob');
    });

    // the peer-CPU device has no parameter rows for modules
    test.runIf(run.device === 'dt2')('a CC sets the knob of a module, which is let go when the module goes and found again when it comes back', async () => {
      const rt = await run.load('midi-module', spec(['test/sine']));
      await selectDynamicMachine(rt, liveArtifacts(rt.session, 'midi-module'));
      const slot = await save(rt, { cc: MODULE_CC, target: 'module', from: FROM, to: 100 });
      await live(rt, slot);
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
      await live(rt, slot, false);
      // its row is gone: the message goes to the firmware, and nothing faults
      await sendCc(rt, 1, MODULE_CC, 0);
      await job((dk) => dk.load(path));
      await live(rt, slot);
      await rt.session.expectNoFault('module knob');
    });
  },
);
