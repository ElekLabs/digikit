import { describe, expect, test } from 'vitest';
import { GAIN, SEND, SINE } from '@digi/regression/runtime/fixtures.ts';
import { SEND3, SENDONLY, withRouteFxSession } from '@digi/regression/runtime/fx-route-live.ts';
import { inspectFxBoot } from '@digi/regression/runtime/fx-session.ts';
import { listLine, MASTER, routingUi, SEND_ROUTE } from '@digi/regression/runtime/fx-routing-ui.ts';
import { DEVICES, FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { deviceProfile } from '@digi/regression/runtime/device-data.ts';

// The FX ROUTING popup in the stock firmware: the stock choice returns the index of a row after the first, and a full send bus offers no SEND. The route legs with PCM are in fx-routes-persist.device.test.ts.

const routeKey = `fx/route/${SEND}`;
const selection = (...indices: number[]) => indices.map((index) => `modules/m${index}.dkm`);

for (const device of DEVICES) {
  const sendCells = deviceProfile(device).limits.send_slots!;
  describe(`${device.toUpperCase()} ${FIRMWARE[device]} FX route popup`, () => {
    const context = withRouteFxSession(device, 'FX routes list/full', {
      image: 'routes',
      initial: 'list',
      presets: {
        // two effects with a page, the second on the master route: the stock choice returns the row after the first
        list: { selection: selection(0, 1, 2), settings: [[routeKey, '00']] },
        // the send cells are taken (the count is the device's `send_slots`); the last effect is on the master route
        full: {
          selection: sendCells > 1 ? selection(2, 3, 4) : selection(2, 4),
          settings: [[`fx/route/${SEND3}`, '00']],
        },
      },
      // both cases are silent
      requireAudible: false,
      // the routes are row word 18, which the ColdFire writes: no audio and no DSP-written word is read
      dsp: 'link',
    });

    test('the FX ROUTING popup returns the picked row of the second effect and offers no SEND on a full send bus', async () => {
      const { fixture, plan, artifacts, slots, rememberEpoch, sendSlots } = context;
      // the stock choice returns the index of a row after the first: row 1 opens the popup of the second effect and the route lands on it
      const listRuntime = await fixture.reload(context.baseline('list'));
      rememberEpoch((await inspectFxBoot(listRuntime, plan, [SINE, GAIN, SEND], artifacts, 'list-boot')).epoch);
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
      const fullIds = sendCells > 1 ? [SEND, SENDONLY, SEND3] : [SEND, SEND3];
      rememberEpoch((await inspectFxBoot(fullRuntime, plan, fullIds, artifacts, 'full-boot')).epoch);
      const fullUi = routingUi(fullRuntime, plan, artifacts, slots);
      const fullRoutes = [...Array<number>(sendCells).fill(SEND_ROUTE), MASTER];
      expect(await fullUi.routes(fullIds.length)).toEqual(fullRoutes);
      expect((await fullUi.sendUsed())!.used, 'every send cell is taken').toBe(sendSlots);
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
