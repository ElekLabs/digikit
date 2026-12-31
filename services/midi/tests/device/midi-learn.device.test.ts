import { liveArtifacts } from '@digi/regression/runtime/artifacts.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { type CardRig } from '@digi/regression/runtime/card-rig-api.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { selectDynamicMachine } from '@digi/regression/runtime/flows/dynamic-machine.ts';
import { panelKeys } from '@digi/regression/runtime/flows/panel-keys.ts';
import { soundWord, storedKnobWord } from '@digi/regression/runtime/machine-list.ts';
import { sendCc } from '@digi/regression/runtime/midi.ts';
import { stackKey } from '@digi/regression/runtime/ui.ts';
import { pollUntil } from '@digi/test-support';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { expect, test } from 'vitest';
import { ask, type LearnState, learnState, live, WITHIN } from './midi-user.ts';

// LEARN of the midi service over the firmware: the push of a data knob names the knob of the page that is open, and the firmware does not get it. test/midi-user
// makes the calls and reads the state.

/** A stock knob of each device: its page and push, its code and its place in the sound. */
const STOCK = {
  dt2: { page: 'FLTR', push: 'PUSH E', code: 36, place: 36 },
  dn2: { page: 'AMP', push: 'PUSH B', code: 64, place: 83 },
  st: { page: 'AMP', push: 'PUSH B', code: 74, place: 41 },
} as const;
/** `dk_midi_learn::stage`, `::slot` and `::reason`, and the kinds of `dk_midi_mapping::target` on track 1. */
const OFF = 0;
const KNOB = 1;
const CONTROL = 2;
const NO_SLOT = 0xff;
const REFUSED = { notHere: -53, track: -46, knob: -101 } as const;
const TARGET = { stock: 1 << 5, module: 2 << 5 } as const;
/** Control change numbers the firmware gives no meaning. */
const CC = { stock: 20, module: 21 } as const;

cardRigs(
  'LEARN makes a mapping by the push of a knob',
  { devices: ['dt2', 'dn2', 'st'], dsp: 'link', symbols: CARD_SYMBOLS, initial: () => ({}), project: true, uploads: true, relaxFs: true, stallMs: 2000 },
  (run: CardRig) => {
    const state = (rt: TestRuntime) => learnState(run, rt);
    const until = (rt: TestRuntime, done: (s: LearnState) => boolean, what: string) => pollUntil(rt.clock, () => state(rt), done, { ...WITHIN, message: () => what });
    const start = async (rt: TestRuntime) => {
      expect((await ask(run, rt, Buffer.from('a'))).result, 'LEARN starts').toBe(0);
      await until(rt, (s) => s.stage === KNOB, 'LEARN waits for a knob');
    };
    const tapNo = (rt: TestRuntime) => rt.ui.tap('NO', { until: { state: () => state(rt), done: (s: LearnState) => s.stage === OFF } });
    const views = async (rt: TestRuntime) => stackKey(await rt.ui.stack());

    /** Push a data knob and wait until LEARN has handled it: nothing of the firmware opens. */
    const push = async (rt: TestRuntime, name: string) => {
      const [before, opened] = [(await state(rt)).serial, await views(rt)];
      let now = await state(rt);
      await rt.ui.tap(name, { until: { state: async () => (now = await state(rt)), done: (s: LearnState) => s.serial !== before } });
      expect(await views(rt), `${name} opens nothing`).toBe(opened);
      return now;
    };
    const refused = async (rt: TestRuntime, name: string, reason: number, where: string) => {
      const s = await push(rt, name);
      expect([s.stage, s.reason], where).toEqual([KNOB, reason]);
    };

    /** Push a knob that can be mapped: LEARN selects it, with `target` and, for a stock knob, its code. */
    const selects = async (rt: TestRuntime, name: string, mapping: { target: number; code?: number }, where: string) => {
      expect(await push(rt, name), where).toMatchObject({ stage: CONTROL, reason: 0, mapping });
    };
    const unchanged = async (read: () => Promise<number>, before: number, what: string) => expect(await read(), what).toBe(before);

    /** A control change for the selected knob: the mapping is saved and works, and this message sets nothing. */
    const control = async (rt: TestRuntime, cc: number, read: () => Promise<number>) => {
      const before = await read();
      await sendCc(rt, 1, cc, 100);
      const saved = await until(rt, (s) => s.stage === KNOB && s.slot !== NO_SLOT, `the mapping of CC ${cc} is saved`);
      expect([saved.reason, saved.mapping.number], 'the control that came').toEqual([0, cc]);
      await live(run, rt, saved.slot);
      expect(await read(), 'the control that was learned sets nothing').toBe(before);
    };
    const becomes = (rt: TestRuntime, read: () => Promise<number>, value: number, what: string) =>
      pollUntil(rt.clock, read, (w) => w === value, { ...WITHIN, message: () => what });

    // one boot: the boot is what the run costs
    test('a push takes a stock knob and a module knob, a tap of NO ends it, and what cannot be mapped is refused', async () => {
      const device = run.device;
      const modules = ['digikit/debug', 'test/midi-user', ...(device === 'dt2' ? ['test/sine'] : [])];
      const rt = await run.load('midi-learn', { modules, selection: modules.map((id) => run.mod(id).name), stableBlocks: 300 });
      const keys = panelKeys(rt);
      if (device === 'dt2') await selectDynamicMachine(rt, liveArtifacts(rt.session, 'midi-learn'));
      const { page, push: knob, code, place } = STOCK[device as keyof typeof STOCK];
      const word = () => soundWord(rt, device, 1, place);

      await keys.tap(page, 400);
      await start(rt);
      // the firmware's page number is how the header sees another page
      const marked = (await state(rt)).page;
      await keys.tap('SRC', 400);
      expect((await state(rt)).page, 'another page has another mark').not.toBe(marked);
      await keys.tap(page, 400);
      expect((await state(rt)).page, 'the same page has its mark again').toBe(marked);
      expect(marked, 'a page is open').not.toBe(0);
      const value = await word();
      await selects(rt, knob, { target: TARGET.stock, code }, 'the stock knob of the page');
      await unchanged(word, value, 'the push changes no value');
      await control(rt, CC.stock, word);
      await sendCc(rt, 1, CC.stock, 90);
      await becomes(rt, word, 90 << 8, 'the control sets the stock knob');

      if (device === 'dt2') {
        const position = deviceProfile(device).adapter!.machine!.param_slots![0]!;
        const slot = () => storedKnobWord(rt, device, 1, position);
        await keys.tap('SRC', 400);
        const before = await slot();
        await selects(rt, 'PUSH B', { target: TARGET.module, code: 0 }, 'the knob of a module');
        await unchanged(slot, before, 'the push changes no value');
        await control(rt, CC.module, slot);
        await sendCc(rt, 1, CC.module, 5);
        await becomes(rt, slot, 5 << 8, 'the control sets the knob of the module');
      }

      await tapNo(rt);

      // the push is the firmware's again: the page shows the value while the knob is held
      await keys.tap(page, 400);
      const ended = (await state(rt)).serial;
      const frame = () => rt.session.frameHash();
      const at = await frame();
      await rt.session.client.inputButton(rt.session.key(knob), true);
      await pollUntil(rt.clock, frame, (f) => f !== at, { ...WITHIN, message: () => 'the page answers the push' });
      await rt.session.client.inputButton(rt.session.key(knob), false);
      expect((await state(rt)).serial, 'LEARN took nothing').toBe(ended);

      await start(rt);
      await keys.tap('PAGE_TRIG', 400);
      await refused(rt, 'PUSH A', REFUSED.knob, 'a knob of the TRIG page');
      await keys.tap('SETTINGS', 500);
      await refused(rt, 'PUSH A', REFUSED.notHere, 'under SETTINGS');
      await keys.tap('SETTINGS', 500);

      if (device === 'st') {
        // the page rule on the Syntakt: each page of a sound track gives its knob
        for (const sound of ['SRC', 'FLTR', 'AMP', 'MOD']) {
          await keys.tap(sound, 400);
          await selects(rt, 'PUSH A', { target: TARGET.stock }, `the ${sound} page`);
        }
        // FX opens the FX track, which cannot be set
        await keys.tap('FX', 400);
        await refused(rt, 'PUSH A', REFUSED.track, 'the FX track');
        await keys.chord('TRK', 'TRIG 1');
        await keys.tap('TEMPO', 500);
        await refused(rt, 'PUSH A', REFUSED.notHere, 'under the TEMPO popup');
        await keys.tap('TEMPO', 500);
        for (const track of [9, 10, 11, 12]) {
          await keys.chord('TRK', `TRIG ${track}`);
          await keys.tap('SRC', 400);
          await refused(rt, 'PUSH A', REFUSED.track, `track ${track}`);
        }
        await keys.chord('TRK', 'TRIG 1');
        await keys.tap('SRC', 400);
        // a list over the page; the tap of NO that closes it ends LEARN too
        await rt.ui.tap('SRC', { held: 'FUNC', until: { view: 'machine_list' } });
        await refused(rt, 'PUSH A', REFUSED.notHere, 'under the machine list');
        await tapNo(rt);
      }
      await rt.session.expectNoFault('LEARN');
    });
  },
);
