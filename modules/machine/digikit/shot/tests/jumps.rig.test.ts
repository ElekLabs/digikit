// The cases of jump-cases.ts on the SHARC voice of both devices.
import { MachineRig, machineSpec, nw, openRig, publish, writePlanes } from '@digi/sharc-rig-kit';
import { describe, expect, it } from 'vitest';
import { FRAMES, MAX_STEP, SINE, jumpCases, largestStep } from './jump-cases.ts';

describe.each(['dn2', 'dt2'] as const)('SHOT while a short fade runs (%s)', (device) => {
  it('does not jump when markers move again', async () => {
    const spec = machineSpec('digikit/shot', device)!;
    const rig = await MachineRig.open(spec, { open: openRig });
    const poke = (a: number, w: number) => rig.poke(a, w);
    const jumps: string[] = [];
    try {
      writePlanes(poke, SINE, SINE);
      publish(poke, nw(rig.built.data[spec.sampleRecords!]!), 0, FRAMES, 48000, 1, 7);
      for (const { name, case: c } of jumpCases()) {
        rig.setParams(Object.entries({ smp: 0, ...c.knobs }));
        rig.trigger();
        const out: number[] = [];
        for (let block = 0; block < c.blocks; block++) {
          const move = c.moves.find((m) => m.block === block);
          if (move) rig.setParams(Object.entries({ smp: 0, ...move.knobs }));
          const b = await rig.block();
          expect(b.returned, b.halt).toBe(true);
          out.push(...b.samples);
        }
        const step = largestStep(out);
        if (!(step <= MAX_STEP)) jumps.push(`${name}: a step of ${step.toFixed(3)}`);
      }
    } finally {
      await rig.close();
    }
    expect(jumps).toEqual([]);
  });
});
