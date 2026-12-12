/**
 * The output guard of the machines service's dispatch code on the Digitone II (the fused scan `DV_GUARD_SCAN` of dispatch-dn2.s) on the SHARC-only rig: the
 * same cases as the Digitakt II's (dsp-guard.rig.test.ts), through a contract machine whose render outputs the words the test gives it
 * (tests/fixtures/modules/dyn-guard-nan/src/dsp/spot_contract.s, swapped in for the fixture's NaN render). The stereo cases (64 words) belong to the track layout.
 */
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { MachineRig, machineSpec, nw, w2f } from '@digi/sharc-rig-kit';
import { GUARD_CASES } from './guard-cases.ts';

const SPOT = path.resolve(import.meta.dirname, '../../../../tests/fixtures/modules/dyn-guard-nan/src/dsp/spot_contract.s');

describe('the output guard on the Digitone II flags exactly the words over the bound', () => {
  const base = machineSpec('test/dyn-guard-nan', 'dn2')!;
  const spec = { ...base, sources: [SPOT] };
  it.each(GUARD_CASES.filter(([, words]) => words.length === 32))('%s', async (_name, words, kind) => {
    const rig = await MachineRig.open(spec);
    try {
      words.forEach((w, k) => rig.poke(nw(rig.built.data._sp_in!) + k, w >>> 0));
      // the edge block is silent; the next one runs the render
      rig.trigger();
      await rig.block('friendly');
      rig.trigger();
      const out = await rig.block('friendly', [[rig.built.data._dv_c! + 36, 1]]);
      expect(out.returned).toBe(true);
      expect(out.faults, 'fault count').toBe(kind === 0 ? 0 : 1);
      if (kind === 0) expect(out.samples.map(Math.fround)).toEqual(words.map((w) => Math.fround(w2f(w))));
      else {
        expect(out.extra[0]![0], 'fault kind').toBe(kind);
        expect(
          out.samples.every((x) => w2f(x) === 0),
          'a faulting block is zeroed',
        ).toBe(true);
      }
    } finally {
      await rig.close();
    }
  });
});
