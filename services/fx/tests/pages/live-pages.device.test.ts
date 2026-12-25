import { describe, expect, test } from 'vitest';
import { epochOf } from '../../../../tests/conformance/lifecycle.ts';
import { SEND } from '@digi/regression/runtime/fixtures.ts';
import { withRouteFxSession } from '@digi/regression/runtime/fx-route-live.ts';
import { inspectFxBoot, withPausedFxProtocol } from '@digi/regression/runtime/fx-session.ts';
import { routingUi, SEND_ROUTE } from '@digi/regression/runtime/fx-routing-ui.ts';
import { mainPage, masterEffectPage, openPages, pageKit, viewPages } from '@digi/regression/runtime/fx-pages-ui.ts';
import { deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { REDRAW } from '@digi/regression/runtime/panel-waits.ts';
import { DEVICES, FIRMWARE } from '@digi/regression/runtime/devices.ts';

// The page lists of the firmware's live views: an effect's page comes, moves with its route and goes with no restart. The plan and the swap of a list are host-tested (services/fx/src/view_pages/tests.rs).

// the card's file of the effect (the preset's selection)
const FILE = 'modules/m0.dkm';
const STOCK = {
  dt2: { key: [12], send: [13, 14, 15], master: [16, 17, 18, 19, 20] },
  dn2: { key: [16], send: [17, 18, 19], master: [20, 21, 22, 23, 24] },
};

for (const device of DEVICES) {
  describe(`${device.toUpperCase()} ${FIRMWARE[device]} live effect pages`, () => {
    const context = withRouteFxSession(device, 'FX live pages', {
      image: 'routes',
      modules: [SEND],
      initial: 'master',
      presets: { master: { selection: ['modules/m0.dkm'], settings: [[`fx/route/${SEND}`, '00']] } },
      requireAudible: false,
      // the views, the kit words and the route words are the ColdFire's
      dsp: 'link',
    });

    test('an effect page follows the load, the route and the unload of its effect', async () => {
      const { fixture, plan, profile, artifacts, slots } = context;
      const runtime = fixture.runtime;
      const { session } = runtime;
      await inspectFxBoot(runtime, plan, [SEND], artifacts, 'boot');
      const stock = STOCK[device];
      const page = profile.fx.page_first;
      const send = page + deviceProfile(device).limits.fx_slots!;
      const ui = routingUi(runtime, plan, artifacts, slots);
      const unload = async () => {
        expect(await withPausedFxProtocol(runtime, (dk) => dk.unloadAndWait(FILE))).toEqual({ result: 0, unloaded: true });
        await session.expectNoFault('unload');
      };
      const epoch = await epochOf(runtime);
      const master = { key: stock.key, send: stock.send, master: [...stock.master, page] };
      expect(await viewPages(runtime), 'at boot, on the master route').toEqual(master);

      await masterEffectPage(runtime);
      await ui.png('master-page');
      const kit = pageKit(runtime, profile);
      const before = await kit.raw(0);
      await kit.setRaw('ENC A', 0, 0x6400);
      expect(await kit.raw(0), 'a knob turn on the page writes the effect word').not.toBe(before);

      // the unload while the page is shown: the view goes back one page
      await unload();
      expect(await viewPages(runtime), 'unloaded').toEqual(stock);
      await ui.png('master-unloaded');
      await mainPage(runtime);

      expect(await withPausedFxProtocol(runtime, (dk) => dk.loadAndWait(FILE))).toEqual({ result: 0, unloaded: false });
      await session.expectNoFault('load');
      expect(await viewPages(runtime), 'loaded live').toEqual(master);

      await ui.open();
      await ui.pickEffect(0, SEND);
      await ui.pickRoute(0);
      await ui.waitRoutes(1, [SEND_ROUTE]);
      expect((await ui.job()).result).toBe(0);
      await ui.leave();
      expect(await viewPages(runtime), 'on the send route').toEqual({
        key: [...stock.key, send],
        send: [...stock.send, page],
        master: stock.master,
      });
      await openPages(runtime);
      for (let i = 0; i < 3; i++) await runtime.ui.tap('DOWN', { until: { ms: 300, why: REDRAW } });
      await ui.png('send-page');
      await mainPage(runtime);

      await unload();
      expect(await viewPages(runtime), 'unloaded from the send route').toEqual(stock);
      expect(await ui.epoch(), 'nothing restarted').toBe(epoch);
    });
  });
}
