/**
 * The Digitone II wrapper of core/dsp-voice (dsp-voice-dn2.s) for a slot whose type no row registers, on the SHARC-only rig: the slot goes back
 * to the stock code without the table walk (under 70 instructions), with the hostile-context registers restored. The Digitakt II wrapper's
 * fall-through is dsp-voice.rig.test.ts ("an unregistered type falls through to the stock renderer").
 */
import { describe, expect, it } from 'vitest';
import { MachineRig, machineSpec, STOCK_BP } from '@digi/sharc-rig-kit';

describe('the Digitone II wrapper of core/dsp-voice', () => {
  it('sends a slot with an unregistered type back to the stock code without the table walk', async () => {
    const rig = await MachineRig.open(machineSpec('test/sine', 'dn2')!);
    try {
      rig.select(1);
      rig.hw(74 + 1, 0); // the slot's machine type: none
      const b = await rig.block(); // a drawn context: the stock code gets its own registers back
      expect(b.halt).toBe('breakpoint');
      expect(b.finalPc).toBe(STOCK_BP);
      expect(b.contextBad, 'the context registers').toEqual([]);
      expect(b.instructions).toBeLessThan(70);
    } finally {
      await rig.close();
    }
  });
});
