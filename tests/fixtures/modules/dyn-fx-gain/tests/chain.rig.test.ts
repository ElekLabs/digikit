import { FxRig, MAX_ROWS, f2w, fxSpec } from '@digi/sharc-rig-kit';
import { expect, test } from 'vitest';

// The serial gain chain of core/fx on the SHARC-only rig: n rows of test/dyn-fx-gain, each with p0 = 0.5 as the runtime publishes it, make the
// master the input times 0.5**n. The loaded-fx-chain device test (runtime/platform/dynfx/tests/loaded-fx-chain.device.test.ts, case "full") proves the
// same with PCM on the emulator for the device's fx_slots rows (3); the rig reaches the chain's limit of MAX_ROWS (4) rows too.
const effect = fxSpec('test/dyn-fx-gain')!;
const f32 = Math.fround;

for (const device of ['dt2', 'dn2'] as const) {
  for (const rows of [1, 3, MAX_ROWS]) {
    test(`${device}: ${rows} gain rows in series give 0.5 ** ${rows}`, async () => {
      const rig = await FxRig.open(
        Array.from({ length: rows }, () => ({
          pc: effect.process,
          state: effect.state,
          desc: effect.desc,
          params: [f2w(0.5)],
        })),
        { sources: effect.sources, device },
      );
      try {
        const gain = 0.5 ** rows;
        let worst = 0;
        let peak = 0;
        for (let k = 0; k < 8; k++) {
          const input = Array.from({ length: 64 }, (_, i) => f32(0.8 * Math.sin(0.05 * (k * 64 + i) + 1)));
          const block = await rig.block(input, 'friendly');
          expect(block.faults, 'no row faulted').toEqual([0, 0, 0, 0]);
          if (k === 0) continue; // the adapter ramps the mix over the first block
          input.forEach((x, i) => {
            worst = Math.max(worst, Math.abs(block.master[i]! - x * gain));
            peak = Math.max(peak, Math.abs(x * gain));
          });
        }
        // a sanity check on the input amplitude times the expected gain, not the gain check (that is the bound below)
        expect(peak).toBeGreaterThan(0.04);
        expect(worst / peak).toBeLessThan(2 ** -20);
      } finally {
        await rig.close();
      }
    });
  }
}
