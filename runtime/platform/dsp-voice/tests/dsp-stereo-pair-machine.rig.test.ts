/**
 * core/dsp-voice and machine contract 1.2 (stereo machines) on the concrete SHARC+ core, Digitakt II, on the SHARC-only rig.
 *
 * A stereo machine returns DK_STEREO and writes R through `out_r`, the odd voice's block of the pair. The even voice leaves a per-track flag,
 * the odd voice keeps R instead of copying L, and the guard checks and zeroes both blocks. A mono 1.1 machine is unchanged: the odd voice copies
 * the even voice's block. The fixture machine (tests/fixtures/dsp/stereo-machine.s) runs on the manifest of test/sine: L is 0.25, parameter
 * word 0 selects R (0: 0.5, 1: 16.0 over the bound, 2: NaN). The Digitone II side is dsp-stereo-slot-machine.rig.test.ts.
 */
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { MachineRig, machineSpec, nw, REC, RECORDS } from '@digi/sharc-rig-kit';

const FIXTURE = path.resolve(import.meta.dirname, '../../../../tests/fixtures/dsp/stereo-machine.s');
// DT2 1.17 stock pan stage: the pair gate is word +0xd8 of the even voice's param record (byte 0x2506ec + 0xdc * 2t + 0xd8)
const gateAddress = (track: number) => 0x2506ec + 0xdc * 2 * track + 0xd8;

async function stereoRig(): Promise<MachineRig> {
  const base = machineSpec('test/sine', 'dt2')!;
  return MachineRig.open({ ...base, sources: [FIXTURE], entry: '_sm_render', noteOn: '_sm_note_on', desc: '_sm_desc' });
}

const only = (xs: number[], v: number) => xs.every((x) => x === Math.fround(v));

/** One note on the pair: the even voice, then the odd voice; the flag as the even voice left it and as the odd voice left it. */
async function run(rig: MachineRig, select = 0) {
  const flagAt = rig.built.data._dv_st! + 4 * rig.track;
  const recAt = RECORDS + rig.voice * REC + 0x1b8;
  rig.setParam('level', select * 256);
  rig.setNote(60, 100);
  rig.trigger();
  const even = await rig.block('friendly', [
    [flagAt, 1],
    [recAt, 1],
  ]);
  const odd = await rig.oddBlockReads('friendly', [[flagAt, 1]]);
  return { even, odd: odd.samples, mid: even.extra[0]![0] ?? 0, after: odd.extra[0]![0] ?? 0, rec: even.extra[1]![0] ?? 0 };
}

describe('machine contract 1.2 on the Digitakt II', () => {
  it('a stereo machine writes R into the odd voice and the odd voice keeps it', async () => {
    const rig = await stereoRig();
    try {
      const a = await run(rig);
      expect(a.even.returned && a.even.faults === 0).toBe(true);
      expect(only(a.even.samples, 0.25)).toBe(true);
      expect(only(a.even.right, 0.5), 'R went to the odd buffer during the even voice').toBe(true);
      expect(only(a.odd, 0.5), 'the odd voice did not copy L over R').toBe(true);
      expect(a.mid, 'set by the even voice').not.toBe(0);
      expect(a.after, 'consumed by the odd one').toBe(0);
      const b = await run(rig); // the flag does not stick
      expect(only(b.even.samples, 0.25) && only(b.odd, 0.5)).toBe(true);
    } finally {
      await rig.close();
    }
  });

  it.each([
    ['over-bound', 1],
    ['nan', 2],
  ])('the guard checks R and zeroes both blocks: %s', async (_name, select) => {
    const rig = await stereoRig();
    try {
      const a = await run(rig, select);
      expect(a.even.faults).toBe(1);
      expect(only(a.even.samples, 0)).toBe(true);
      expect(only(a.odd, 0), 'R is zeroed and the odd voice copies the silent L').toBe(true);
      expect(a.after).toBe(0);
      expect(a.rec & 0xff, 'the voice ends').toBe(0);
    } finally {
      await rig.close();
    }
  });

  it('a mono machine is unchanged: the odd voice copies L', async () => {
    const rig = await MachineRig.open(machineSpec('test/sine', 'dt2')!);
    try {
      const flagAt = rig.built.data._dv_st! + 4 * rig.track;
      rig.setParam('level', 0x7f00);
      rig.setNote(60, 100);
      rig.trigger();
      await rig.block('friendly');
      await rig.block('friendly');
      const even = await rig.block('friendly', [[flagAt, 1]]);
      expect(even.right.every(Number.isNaN), 'a mono machine leaves the odd buffer alone').toBe(true);
      expect(even.extra[0]![0] ?? 0).toBe(0);
      const odd = await rig.oddBlock();
      expect(odd).toEqual(even.samples);
      expect(Math.max(...odd.map(Math.abs))).toBeGreaterThan(0.1);
    } finally {
      await rig.close();
    }
  });

  it('the status bit is not confused with the voice end: DK_OK | DK_STEREO continues the voice', async () => {
    // (DK_DONE | DK_STEREO ending it is in the SHOT tests)
    const rig = await stereoRig();
    try {
      expect((await run(rig)).rec & 0xff, 'DK_OK | DK_STEREO: running').not.toBe(0);
    } finally {
      await rig.close();
    }
  });

  it('a flag left by an even voice whose odd voice did not run does not leak', async () => {
    // the engine runs the odd voice after the even one; a rig that skips it must not see the guard scan a stale odd buffer
    const rig = await stereoRig();
    try {
      const flagAt = rig.built.data._dv_st! + 4 * rig.track;
      rig.setParam('level', 0);
      rig.setNote(60, 100);
      rig.trigger();
      const first = await rig.block('friendly', [[flagAt, 1]]);
      expect(first.extra[0]![0] ?? 0).not.toBe(0);
      const again = await rig.block('friendly'); // no odd block in between
      expect(again.faults).toBe(0);
      expect(only(again.samples, 0.25)).toBe(true);
    } finally {
      await rig.close();
    }
  });

  it('a stereo machine sets the stock pair gate, a mono machine leaves it', async () => {
    const rig = await stereoRig();
    try {
      const at = gateAddress(rig.track);
      const gate = async (r: MachineRig) => ((await r.block('friendly', [[at, 1]])).extra[0]![0] ?? 0);
      rig.setParam('level', 0);
      rig.setNote(60, 100);
      expect(await gate(rig), 'nothing ran yet').toBe(0);
      rig.trigger();
      expect(await gate(rig), 'stereo pair path of the stock pan stage').toBe(1);
      rig.poke(nw(at), 0);
      expect(await gate(rig), 'every block, a stale 0 cannot stay').toBe(1);

      const mono = await MachineRig.open(machineSpec('test/sine', 'dt2')!);
      try {
        mono.setParam('level', 0x7f00);
        mono.setNote(60, 100);
        mono.trigger();
        await mono.block('friendly');
        expect(await gate(mono)).toBe(0);
      } finally {
        await mono.close();
      }
    } finally {
      await rig.close();
    }
  });
});
