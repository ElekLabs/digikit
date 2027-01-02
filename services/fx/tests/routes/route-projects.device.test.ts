import { expect, test } from 'vitest';
import { pollUntil, word } from '@digi/test-support';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { type CardRig } from '@digi/regression/runtime/card-rig-api.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { deviceProfile, fxProfile } from '@digi/regression/runtime/device-data.ts';
import { viewPages } from '@digi/regression/runtime/fx-pages-ui.ts';
import { listLine, MASTER, routingUi, SEND_ROUTE } from '@digi/regression/runtime/fx-routing-ui.ts';
import { halfword, pokeHalfword } from '@digi/regression/runtime/fx-track-ui.ts';
import { rootsOf } from '@digi/regression/runtime/image-roots.ts';
import {
  loadProject,
  ProjectLog,
  saveProjectAs,
  savePanelProject,
  type ProtocolRun,
} from '@digi/regression/runtime/project-kit.ts';
import { idHash } from '@digi/regression/runtime/project-store.ts';
import { rows, FXR } from '@digi/regression/runtime/dsp-state.ts';

// The route of an effect is saved in the project (docs/design/digikit-project.md section 9, "Routes for each project"): two projects with different routes, loaded one after the
// other, move the effect. The firmware facts are the stock project load that brings the settings, the route word of the DSP row the move changes, the page lists of the effect
// views and the send amounts in the Sound words. The rules (which effect moves first, playing, no project) are host tests (services/fx/tests/route_moves.rs and src).

const DEBUG = 'digikit/debug';
const FX = 'test/dyn-fx-gain-send';
const WANTS_SEND = 'test/dyn-fx-gain-sendonly';
const STABLE_BLOCKS = 300;

cardRigs(
  'fx route of each project',
  {
    dsp: 'link',
    roots: [...rootsOf('rt-dynfx'), 'core/ui'],
    symbols: [...CARD_SYMBOLS, 'fx.rows'],
    initial: () => ({}),
    project: true,
    uploads: true,
    relaxFs: true,
    stallMs: 2000,
  },
  (run: CardRig) => {
    const profile = fxProfile(run.device);
    const fx = profile.fx;
    const slots = deviceProfile(run.device).limits.fx_slots;

    test('a project load moves the effect to the route that project saved, with its amounts', async () => {
      const rt: TestRuntime = await run.load('fx-routes', {
        modules: [DEBUG, FX],
        selection: [DEBUG, FX].map((id) => run.mod(id).name),
        stableBlocks: STABLE_BLOCKS,
      });
      const usb: ProtocolRun = (f) => run.usb(rt, f);
      const log = await ProjectLog.openBoot(usb, rt.clock);
      await log.until('STABLE', () => true, { what: 'STABLE at the start' });
      const sendAt = (await word(rt.session, fx.kit_ptr)) + fx.sound_off + 0x14 + 2 * fx.send_indices[0]!;
      const ui = routingUi(rt, run.plan, run.artifacts, slots);

      /** Waits until the effect runs on `route`, its pages are listed there and track 1 of the kit sends `amount`. */
      const expectState = async (route: number, amount: number, why: string) => {
        const read = async () => ({
          route: (await rows(rt.session, run.plan, slots))[0]![FXR.ROUTE]!,
          sendPages: (await viewPages(rt)).key.length - 1,
          amount: (await halfword(rt.session, sendAt)) >>> 8,
        });
        const want = { route, sendPages: route === SEND_ROUTE ? 1 : 0, amount };
        const got = await pollUntil(rt.clock, read, (v) => JSON.stringify(v) === JSON.stringify(want), {
          withinMs: 30_000,
          message: `${JSON.stringify(want)} ${why}`,
        });
        expect(got, why).toEqual(want);
      };
      /** The pick in FX ROUTING of the other route than `from`. */
      const pick = async (from: number) => {
        const to = from === SEND_ROUTE ? MASTER : SEND_ROUTE;
        expect((await ui.open()).items).toEqual([listLine(FX, from)]);
        await ui.pickEffect(0, FX);
        await ui.pickRoute(to === SEND_ROUTE ? 0 : 1);
        await ui.waitRoutes(1, [to]);
        expect((await ui.job()).result).toBe(0);
        await ui.leave();
      };
      const amount = (value: number) => pokeHalfword(rt.session, sendAt, value << 8);
      const load = (slot: number, from: number) =>
        loadProject(rt, slot, { events: log, from, saved: [0, 1], dirty: 'discard' });

      // project A: the effect on the master; its parked send amount is 40
      await expectState(SEND_ROUTE, 0, 'at the start, on the default route');
      await amount(40);
      await savePanelProject(rt, { events: log, from: 0 });
      await pick(SEND_ROUTE);
      await savePanelProject(rt, { events: log, from: 0 });
      // project B: the effect on the send bus, amount 21
      await pick(MASTER);
      await amount(21);
      await saveProjectAs(rt, 1, { events: log, from: 0 });
      await expectState(SEND_ROUTE, 21, 'as project B was saved');

      await load(0, 1);
      await expectState(MASTER, 40, 'after the load of project A');
      // the list shows the route the project gives
      expect((await ui.open()).items).toEqual([listLine(FX, MASTER)]);
      await ui.leave();
      await load(1, 0);
      await expectState(SEND_ROUTE, 21, 'after the load of project B');
      await load(0, 1);
      await expectState(MASTER, 40, 'after the load of project A again');
    });

    // one send cell only: with a second one the effect finds a free cell and nothing is refused
    test.skipIf(deviceProfile(run.device).limits.send_slots !== 1)('an effect that a project cannot load for want of the send cell stays in it and comes back when the cell is free', async () => {
      const rt: TestRuntime = await run.load('fx-routes-return', {
        modules: [DEBUG, WANTS_SEND, FX],
        selection: [DEBUG, WANTS_SEND].map((id) => run.mod(id).name),
        stableBlocks: STABLE_BLOCKS,
      });
      const usb: ProtocolRun = (f) => run.usb(rt, f);
      const log = await ProjectLog.openBoot(usb, rt.clock);
      await log.until('STABLE', () => true, { what: 'STABLE at the start' });
      const loaded = async () => (await usb((dk) => dk.modules())).map((m) => m.name);
      const restored = (what: number) => (e: { args: number[] }) => e.args[1] === what && e.args[4]! >>> 0 === idHash(WANTS_SEND);
      const live = async (op: 'load' | 'unload', id: string) => {
        const end = await usb((dk) => (op === 'load' ? dk.loadAndWait(run.mod(id).name) : dk.unloadAndWait(run.mod(id).name)));
        expect(end.result, `${op} of ${id}`).toBe(0);
      };

      // project A has the one effect that wants the cell; then the other takes the cell, saved as project B
      await savePanelProject(rt, { events: log, from: 0 });
      await live('unload', WANTS_SEND);
      await live('load', FX);
      await saveProjectAs(rt, 1, { events: log, from: 0 });

      // the load of A cannot load its effect: the other one stays
      let since = await log.mark();
      await loadProject(rt, 0, { events: log, from: 1, saved: [0, 1], dirty: 'discard' });
      await log.until('PROJECT_MODULE', restored(4), { since, what: 'the effect of A is refused' });
      // the save keeps it in the list
      await savePanelProject(rt, { events: log, from: 0 });
      expect(await loaded()).not.toContain(WANTS_SEND);

      // the user frees the cell: it comes back
      since = await log.mark();
      await live('unload', FX);
      await log.until('PROJECT_MODULE', restored(2), { since, what: 'the effect of A is loaded again' });
      expect(await loaded()).toContain(WANTS_SEND);
      expect((await rows(rt.session, run.plan, slots))[0]![FXR.ROUTE]!).toBe(SEND_ROUTE);
    });
  },
);
