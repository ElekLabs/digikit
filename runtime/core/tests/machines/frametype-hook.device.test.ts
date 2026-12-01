// device-literals: allow (the fixture module of this fact is the one of the device that has the frame builder site)
import { expect, test } from 'vitest';
import { deviceIds, pollUntil, word, type Device } from '@digi/test-support';
import { cardRig } from '@digi/regression/runtime/card-rig.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import { FIRMWARE, describeOn } from '@digi/regression/runtime/devices.ts';
import { portAnchorAddress, portDeclaration } from '@digi/regression/runtime/device-data.ts';
import { pickSine } from '@digi/regression/runtime/panel-waits.ts';
import { dynType } from '@digi/regression/runtime/project-kit.ts';
import { DN2_TX_TYPE_TRACK1_112, expectLoaded, tableSymbols } from '../machines/machines-kit.ts';
import { armTrace, readTrace } from '../ext-facts/pc-trace.ts';

/**
 * O3 (docs/plans/extensibility.md section 14): a service hook inside `vector_191_handler`, the frame builder's interrupt entry (`cf.machine.hook.frametype`, declared `above_ui`),
 * runs as the frame type needs. Two facts the firmware shows: the hook site is entered from interrupt context (the PC probe at the site records the interrupt priority level of every
 * hit: above zero, so no task), and with the machines service loaded the TX frame word of the track carries the run-time machine's own type, where the stock code sends FM TONE's type 0.
 * The device is the one whose port file names the site; its fixture is the one of machine-rows-dn2, whose record this test shares.
 */
const SITE = 'cf.machine.site.frametype';
const ID = 'test/dyn-dn2';
const has = (d: Device) => (portDeclaration(d, FIRMWARE[d]).anchor ?? []).some((a) => a.name === SITE);

for (const device of deviceIds().filter(has)) {
  describeOn(device, `${device} the frame type hook runs in the frame builder's interrupt`, () => {
    const run = cardRig(device, 'frametype-hook', { dsp: 'sharc', roots: RT, symbols: tableSymbols(device), initial: () => ({}) });

    test('the frametype site is hit at interrupt level and the TX frame carries the own type', async () => {
      const plain = await run.first();
      await plain.ui.tap('TRIG 1', { until: { drained: true } });
      expect((await word(plain.session, DN2_TX_TYPE_TRACK1_112)) >>> 16, 'no service: the stock code sends FM TONE type 0').toBe(0);

      const rt = await run.load('with-machines', { modules: [ID], selection: [run.mod(ID).name] });
      const { session } = rt;
      await expectLoaded(rt, run);
      const site = portAnchorAddress(device, FIRMWARE[device], SITE);
      await armTrace(session, {
        taskPtr: portAnchorAddress(device, FIRMWARE[device], 'cf.rtos.value.current_tcb'),
        keep: 4000,
        probes: [{ pc: site, label: 'frametype' }],
      });

      const type = await dynType(session, run.plan, ID, 'dyn_pluck');
      await pickSine(rt, 5);
      await rt.ui.tap('TRIG 1', { until: { drained: true } });
      const tx = await pollUntil(rt.clock, () => word(session, DN2_TX_TYPE_TRACK1_112), (w) => w >>> 16 === type, {
        withinMs: 3000,
        message: 'the TX frame carries the machine type of track 1',
        intervalMs: 50,
      });
      expect(tx >>> 16, 'the hook sends the own type of the run-time machine').toBe(type);

      const { hits, counts } = await readTrace(session, { allowTruncated: true });
      const levels = [...new Set(hits.map((h) => h.ipl))];
      console.log(`O3 ${device}: ${counts.frametype} hits of the site, interrupt levels ${JSON.stringify(levels)}`);
      expect(counts.frametype, 'the frame builder reached the hook site').toBeGreaterThan(0);
      expect(
        hits.filter((h) => h.ipl === 0).length,
        'the site is entered from an interrupt: no kept hit (the first 4000) at the task level',
      ).toBe(0);
      await session.expectNoFault('frametype hook');
    }, 900_000);
  });
}
