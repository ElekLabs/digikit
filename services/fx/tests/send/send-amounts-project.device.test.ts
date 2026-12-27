import { expect, test } from 'vitest';
import { pollUntil, word } from '@digi/test-support';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { type CardRig } from '@digi/regression/runtime/card-rig-api.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { fxProfile } from '@digi/regression/runtime/device-data.ts';
import { rootsOf } from '@digi/regression/runtime/image-roots.ts';
import { closeToMain, moveCursor } from '@digi/regression/runtime/menu-cursor.ts';
import { halfword, kitMenu, kitSlotOne, pokeHalfword, setAmount } from '@digi/regression/runtime/fx-track-ui.ts';
import {
  loadProject,
  ProjectLog,
  saveProjectAs,
  savePanelProject,
  type DirtyAnswer,
  type ProtocolRun,
} from '@digi/regression/runtime/project-kit.ts';
// The send amounts of each kit in the project (docs/design/digikit-project.md section 9, "Send amounts for each kit"), on the rig of the project service's tests. The effect runs on
// the send bus by default and the card holds no device-wide amount, so the start amount is 0. Two kits with their own amounts are saved, another project is saved beside them, a kit is cleared there and the first is loaded, and a restart and loads follow;
// Load Kit gives the start amount.
// The firmware facts are the stock load, save and restart, the zeros that the loader and the initialiser write, and the caller of the kit loader that tells a kit file apart; the
// rules are host tests (services/fx/tests/send_amounts.rs).

const DEBUG = 'digikit/debug';
const FX = 'test/dyn-fx-gain-send';
const STABLE_BLOCKS = 300;
/** The amount of a kit that has none of its own: the card holds no `fx/send` setting. */
const START = 0;

cardRigs(
  'fx send amounts of each kit',
  {
    dsp: 'link',
    roots: rootsOf('rt-dynfx'),
    symbols: CARD_SYMBOLS,
    initial: () => ({}),
    project: true,
    uploads: true,
    relaxFs: true,
    stallMs: 2000,
  },
  (run: CardRig) => {
    const profile = fxProfile(run.device);
    const fx = profile.fx;
    const spec = () => ({
      modules: [DEBUG, FX],
      selection: [DEBUG, FX].map((id) => run.mod(id).name),
      stableBlocks: STABLE_BLOCKS,
    });

    test('each kit keeps its own amounts over a save, another project, a restart and a kit load', async () => {
      let rt: TestRuntime = await run.load('fx-amounts', spec());
      const usbOf =
        (r: TestRuntime): ProtocolRun =>
        (f) =>
          run.usb(r, f);
      let log = await ProjectLog.openBoot(usbOf(rt), rt.clock);
      await log.until('STABLE', () => true, { what: 'STABLE at the start' });
      const firstKit = await word(rt.session, fx.kit_ptr);
      const stride = rt.session.options.device === 'dn2' ? 0x5d71 : 0x5574;
      /** The halfword of the send of `track` in the kit of pattern A0n. */
      const at = (n: number, track: number) =>
        firstKit + (n - 1) * stride + fx.sound_off + fx.sound_stride * track + 0x14 + 2 * fx.send_indices[0]!;
      const amount = async (n: number, track: number) => (await halfword(rt.session, at(n, track))) >>> 8;
      /** Waits until tracks 1 and 2 of the kits of A01 and A02 hold `want` ([A01 track 1, A01 track 2, A02 track 1]). */
      const expectKits = async (want: readonly number[], why: string) => {
        const read = async () => [await amount(1, 0), await amount(1, 1), await amount(2, 0)];
        const got = await pollUntil(rt.clock, read, (v) => v.join() === want.join(), {
          withinMs: 5000,
          message: `the amounts ${want.join()} ${why}`,
        });
        expect(got, why).toEqual(want);
      };
      const toPattern = async (n: number) => {
        await rt.ui.tap(`TRIG ${n}`, {
          held: 'PTN',
          until: {
            state: () => word(rt.session, fx.kit_ptr),
            done: (live) => live === firstKit + (n - 1) * stride,
            what: `the kit of pattern A0${n}`,
          },
        });
      };
      const screen = async () => (await rt.session.client.framebufferGet({ hash: true, data: true })).data_b64!;
      /** A key that changes what is on the screen (a page of the view): it ends when the screen shows it. */
      const press = async (key: string) => {
        const was = await screen();
        await rt.ui.tap(key, { until: { state: screen, done: (now: string) => now !== was, what: `the screen after ${key}` } });
      };
      /** A key that opens or closes a view (a menu, a confirm box). */
      const open = (key: string) =>
        rt.ui.tap(key, { until: { stack: (now, before) => now[0]?.view !== before[0]?.view, what: `the view after ${key}` } });
      /** The second FX page: the send knobs. */
      const sendPage = async () => {
        await press('FX');
        await press('FX');
      };
      /** A01 by the knob, A02 by its word (the Sound word is what a turn writes). */
      const put = async (a01: number, a02: number) => {
        await toPattern(2);
        await pokeHalfword(rt.session, at(2, 0), a02 << 8);
        await toPattern(1);
        await sendPage();
        await setAmount(rt, profile, 'ENC A', 0, a01);
        await press('NO');
      };

      /** SETTINGS > PATTERN (row 2) > CLEAR (row 1) > KIT DATA (row 1), confirmed. */
      const clearKit = async () => {
        await rt.ui.tap('SETTINGS', { until: { view: 'settings' } });
        for (const row of [2, 1, 1]) {
          await moveCursor(rt, row);
          await open('YES');
        }
        await open('YES');
        // the screen is the main screen again, and SETTINGS would open where the clear was: back out of it, so the next flow starts at the top
        await open('SETTINGS');
        await closeToMain(rt);
      };
      /** The kit menu of the PRESET key, on entry 0 (load) or 1 (save), its slot 1, confirmed. */
      const kitFile = async (entry: number) => {
        await kitMenu(rt, entry);
        await open('YES');
        await kitSlotOne(rt);
        await open('YES');
      };

      // the effect arrives and no project has amounts yet
      await expectKits([START, START, START], 'at the start');
      await put(40, 90);
      await expectKits([40, START, 90], 'after the turns');
      await savePanelProject(rt, { events: log, from: 0 });

      const load = (slot: number, from: number, dirty: DirtyAnswer = 'discard') =>
        loadProject(rt, slot, { events: log, from, saved: [0, 1], dirty });

      // Load Kit: the kit file holds no amount and it is not the kit's own, so the kit gets the start amount
      await kitFile(1);
      await open('YES');
      await closeToMain(rt);
      await put(20, 55);
      await kitFile(0);
      await expectKits([START, START, 55], 'after Load Kit into A01');
      await closeToMain(rt);

      // project B, other amounts; a cleared kit there and then the load of A must bring A's amounts, not B's and not zeros
      await put(21, 56);
      await saveProjectAs(rt, 1, { events: log, from: 0 });
      await clearKit();
      await expectKits([0, 0, 56], 'after the clear of A01: a clear stays');
      await load(0, 1);
      await expectKits([40, START, 90], 'after the load of project A, with a clear before it');
      await load(1, 0);
      await expectKits([21, START, 56], 'after the load of project B');

      rt = await run.restart(rt);
      log = await ProjectLog.openBoot(usbOf(rt), rt.clock);
      await log.until('STABLE', () => true, { what: 'STABLE after the restart' });
      await load(0, 0);
      await expectKits([40, START, 90], 'after the restart and the load of project A');
      await load(1, 0);
      await expectKits([21, START, 56], 'after the restart and the load of project B');
    });
  },
);
