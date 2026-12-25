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
import { MachineRig, machineSpec, nw, REC, RECORDS, TABLE } from '@digi/sharc-rig-kit';
import { ROW_STATE, ROW_STEREO } from './row-state.ts';

const FIXTURE = path.resolve(import.meta.dirname, '../../../../tests/fixtures/dsp/stereo-machine.s');
// DT2 1.17 stock pan stage: the pair gate is word +0xd8 of the even voice's param record (byte 0x2506ec + 0xdc * 2t + 0xd8)
const gateAddress = (track: number) => 0x2506ec + 0xdc * 2 * track + 0xd8;
/** The state word of the machine's voice row, the first row of the rig's table. */
const STATE_WORD = TABLE + 4 * ROW_STATE;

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

  /** One block of a note on the current track: the stock note start wrote the gate 0, then the block hook and the voice ran. */
  async function note(rig: MachineRig) {
    rig.poke(nw(gateAddress(rig.track)), 0);
    rig.trigger();
    const out = await rig.block('friendly', [
      [gateAddress(rig.track), 1],
      [STATE_WORD, 1],
    ]);
    return { gate: out.extra[0]![0] ?? 0, state: (out.extra[1]![0] ?? 0) >>> 0 };
  }

  // Without the bit the block hook writes no gate, so a gate of 1 here is the dispatch code's own write: the first note after a load, and an image whose hook does not set the gate.
  it('a render that returns DK_STEREO writes the pair gate itself and marks its row, keeping the track bits', async () => {
    // The fixture declares nothing about stereo (the desc of test/sine), as a module packed earlier: the status of `render` is all there is.
    const rig = await stereoRig();
    try {
      rig.setNote(60, 100);
      expect(await note(rig), 'first note on track 1').toEqual({ gate: 1, state: (ROW_STEREO | 0b01) >>> 0 });
      rig.select(1);
      expect((await note(rig)).state, 'track 2 adds its bit').toBe((ROW_STEREO | 0b11) >>> 0);
      rig.poke(nw(STATE_WORD), 0); // as the service publishes a row
      expect((await note(rig)).gate, 'after a publish: the dispatch write alone').toBe(1);
    } finally {
      await rig.close();
    }
  });

  // the other order: the state word holds track bits (zeroed state) before the machine is known to be stereo
  it('keeps the track bits that were there before the first stereo render', async () => {
    const rig = await stereoRig();
    try {
      rig.setNote(60, 100);
      rig.poke(nw(STATE_WORD), 0b110);
      expect((await note(rig)).state, 'a new track sets its bit and the stereo bit').toBe((ROW_STEREO | 0b111) >>> 0);
      expect((await note(rig)).state, 'a track whose bit is set').toBe((ROW_STEREO | 0b111) >>> 0);
    } finally {
      await rig.close();
    }
  });

  it('a mono machine never writes the gate or marks its row', async () => {
    const rig = await MachineRig.open(machineSpec('test/sine', 'dt2')!);
    try {
      rig.setParam('level', 0x7f00);
      rig.setNote(60, 100);
      for (let n = 0; n < 2; n++) expect(await note(rig)).toEqual({ gate: 0, state: 0b01 });
    } finally {
      await rig.close();
    }
  });
});
