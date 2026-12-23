import { expect, test } from 'vitest';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { patchkit } from '@digi/regression/runtime/patchkit.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import { topChanged } from '@digi/regression/runtime/ui.ts';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  firmware:
    "the stock SAMPLING page draws on a boot that claimed the runtime's memory from the firmware's heap: only the firmware's Project constructor and allocator show the uninitialised recorder state that a claim can expose; the switch that turns the zeroing on is a unit test of the runtime",
  devices: { where: 'capabilities.sample_pool', is: 'stock' },
  dsp: 'zero',
  plusdrive: true,
});

/**
 * The stock SAMPLING page draws on a card that holds the system package (finding 218). The Project constructor of the stock firmware leaves the recorder state (Project+0xd4) to the
 * power-on clear of the heap; the runtime's claims at boot move the Project onto memory a boot step freed dirty, and the page then draws nothing. The runtime zeroes every block the firmware's
 * operator new gives from its first claim on, so the page shows what the stock firmware shows. Only the firmware's own page and allocator show this: the switch is a unit test of `memory`.
 */
cardRigs(
  'the stock SAMPLING page after the runtime claimed its memory',
  {
    dsp: 'zero',
    roots: RT,
    patchExec: patchkit,
    symbols: CARD_SYMBOLS,
    initial: () => ({}),
  },
  (h) => {
    test('SAMPLING opens a page that draws', async () => {
      const rt = await h.load('sampling-page', { modules: [], selection: [] });
      const { session, ui } = rt;
      const frame = async () => {
        const f = await session.client.framebufferGet({ data: true, hash: true });
        return { hash: f.sha256, lit: Buffer.from(f.data_b64 ?? '', 'base64').filter((b) => b !== 0).length };
      };
      const before = await frame();
      await ui.tap('SAMPLING', { until: { stack: (now, was) => topChanged(now, was), what: 'the sampler view is on top' } });
      // the screen is redrawn once the view is on top, and the picture it shows is what counts: a black one is the fault
      const after = await pollEmulated(session, frame, (f) => f.hash !== before.hash, { emulatedMs: 5000, intervalMs: 100, message: 'the screen changed after SAMPLING' });
      expect(after.lit, 'the SAMPLING page has pixels').toBeGreaterThan(0);
      await session.expectNoFault('SAMPLING page');
    }, 300_000);
  },
);
