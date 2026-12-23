import { describe, expect, test } from 'vitest';
import { GAIN, SEND } from '@digi/regression/runtime/fixtures.ts';
import { SEND3, SENDONLY, withRouteFxSession } from '@digi/regression/runtime/fx-route-live.ts';
import { inspectFxBoot } from '@digi/regression/runtime/fx-session.ts';
import { listLine, MASTER, routingUi, SEND_ROUTE } from '@digi/regression/runtime/fx-routing-ui.ts';
import { type PatchedSession } from '@digi/test-support/device/test-runtime';
import { serviceHash } from '@digi/dk-session';
import { loadCode } from '@digi/regression/runtime/load-states.ts';
import { DEVICES, FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  firmware:
    'the stock choice popup that returns the picked index, and the routes offered at a full send bus (also host-tested: services/fx/src/route_menu/tests.rs, sends/tests.rs)',
  dsp: 'link',
  modules: ['test/dyn-fx-gain', 'test/dyn-fx-gain-send', 'test/dyn-fx-gain-sendonly', 'core/services/fx'],
  aliases: { 'test/dyn-fx-gain-send-3': 'test/dyn-fx-gain-send' },
  plusdrive: true,
});

// The FX ROUTING popup in the stock firmware: the stock choice returns the index of a row after the first, and a full send bus offers no SEND. The route legs with PCM are in route-persistence.device.test.ts.

const E_PLAN_FIT = loadCode('E_PLAN_FIT');
async function refusalAt(runtime: PatchedSession, index: number) {
  await runtime.session.client.call('run.mode', { mode: 'free' });
  const { state, detail } = (await runtime.dk.loadStates())[index]!;
  await runtime.session.client.call('run.mode', { mode: 'paused' });
  return { state, detail };
}

const routeKey = `fx/route/${SEND}`;
const selection = (...indices: number[]) => indices.map((index) => `modules/m${index}.dkm`);

for (const device of DEVICES) {
  const { send_slots: sendCells, send_rows: sendRows } = deviceProfile(device).limits;
  // an effect that can run on a send bus claims one `fx.send_rows` row of the fx service wherever its route is. A full bus offers no SEND to an effect on the master route only with one more send-capable effect than send cells; a device with as many rows as cells refuses that effect at the plan instead (E_PLAN_FIT on the pool `fx.send_rows`).
  const fullBusReachable = sendRows! > sendCells!;
  describe(`${device.toUpperCase()} ${FIRMWARE[device]} FX route popup`, () => {
    const context = withRouteFxSession(device, 'FX routes list/full', {
      image: 'routes',
      modules: [GAIN, SEND, SENDONLY, SEND3],
      initial: 'list',
      presets: {
        // two effects with a page, the second on the master route: the stock choice returns the row after the first
        list: { selection: selection(0, 1), settings: [[routeKey, '00']] },
        // the send cells are taken (the count is the device's `send_slots`); the last effect is on the master route
        full: {
          selection: sendCells! > 1 ? selection(1, 2, 3) : selection(1, 3),
          settings: [[`fx/route/${SEND3}`, '00']],
        },
      },
      // both cases are silent
      requireAudible: false,
      // the routes are row word 18, which the ColdFire writes: no audio and no DSP-written word is read
      dsp: 'link',
    });

    test('the FX ROUTING popup returns the picked row of the second effect and offers no SEND on a full send bus', async () => {
      const { fixture, plan, artifacts, slots, sendSlots } = context;
      // the stock choice returns the index of a row after the first: row 1 opens the popup of the second effect and the route lands on it
      const listRuntime = await fixture.reload(context.baseline('list'));
      await inspectFxBoot(listRuntime, plan, [GAIN, SEND], artifacts, 'list-boot');
      const listUi = routingUi(listRuntime, plan, artifacts, slots);
      expect(await listUi.routes(2), 'both effects start on the master route').toEqual([MASTER, MASTER]);
      expect((await listUi.open()).items).toEqual([listLine(GAIN, MASTER), listLine(SEND, MASTER)]);
      expect((await listUi.pickEffect(1, SEND)).items, 'the second row is the second effect').toEqual([
        'SEND',
        'MASTER',
      ]);
      await listUi.pickRoute(0);
      await listUi.waitRoutes(2, [MASTER, SEND_ROUTE]);
      await listUi.leave();

      // the full send bus read from the popup window: no free send cell, so the effect on the master route is not offered SEND
      const fullRuntime = await fixture.reload(context.baseline('full'));
      const wantedIds = sendCells! > 1 ? [SEND, SENDONLY, SEND3] : [SEND, SEND3];
      // no row for the last send-capable effect: the plan refuses it on `fx.send_rows` and the others load
      const fullIds = fullBusReachable ? wantedIds : wantedIds.slice(0, -1);
      await inspectFxBoot(
        fullRuntime,
        plan,
        fullIds,
        artifacts,
        'full-boot',
        wantedIds.map((_, i) => (i < fullIds.length ? 0 : E_PLAN_FIT)),
      );
      // the boot left the session paused: the runtime answers the LOADS request while it runs
      const refusal = fullBusReachable ? undefined : await refusalAt(fullRuntime, fullIds.length);
      expect(refusal, 'no refusal where the plan holds every effect; else the send rows of the fx service are short').toEqual(
        fullBusReachable ? undefined : { state: 'REFUSED', detail: [serviceHash('fx'), serviceHash('send_rows')] },
      );
      const fullUi = routingUi(fullRuntime, plan, artifacts, slots);
      const fullRoutes = [...Array<number>(sendCells!).fill(SEND_ROUTE), ...(fullBusReachable ? [MASTER] : [])];
      expect(await fullUi.routes(fullIds.length)).toEqual(fullRoutes);
      expect((await fullUi.sendUsed())!.used, 'every send cell is taken').toBe(sendSlots);
      if (!fullBusReachable) return;
      await fullUi.open();
      expect(
        (await fullUi.pickEffect(fullIds.length - 1, SEND3)).items,
        'no free send cell: SEND is not offered',
      ).toEqual(['MASTER']);
      await fullUi.pickRoute(0);
      await fullUi.leave();
    });
  });
}
