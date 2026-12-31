/** The musical mapping of Resonator Bank (src/dsp/bands.inc) on the SHARC-only rig: the knobs against the table in words. */
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { RawRig, f2w, w2f } from '@digi/sharc-rig-kit';

const REPO = path.resolve(import.meta.dirname, '../../../../..');
const INCLUDES = [path.join(REPO, 'sdk'), path.resolve(import.meta.dirname, '../src/dsp')];
const OUT = 0x20080000;

const HARNESS = `
#include "dsp/util/exp2.inc"
#include "bands.inc"
.SECTION/PM seg_pmco;
.GLOBAL _h_bands;
_h_bands:
    I0 = ${OUT};
    JUMP _rbnk_bands;
`;

let rig: RawRig;

beforeAll(async () => {
  rig = await RawRig.open({ objects: [{ text: HARNESS, includes: INCLUDES, base: 0xb90000 }], returnSw: 0xb9f000 });
}, 120_000);

afterAll(async () => {
  await rig?.close();
});

const top = 0.45 * 48000;

// knobs -> the eight frequencies in Hz (FREQ: 20 Hz to 5 kHz in the middle; SPRD: 0 to 2 octaves a step) and Q (0.7 to 50)
const TABLE: { knobs: [number, number, number]; hz: number[]; q: number }[] = [
  { knobs: [0, 0, 0], hz: Array<number>(8).fill(20), q: 0.7 },
  { knobs: [1, 0, 1], hz: Array<number>(8).fill(5000), q: 50 },
  { knobs: [0.5, 0, 0.5], hz: Array<number>(8).fill(20 * Math.sqrt(250)), q: 0.7 * Math.sqrt(50 / 0.7) },
  // two octaves a step: 3.5 steps below 5 kHz to 3.5 above, held at 20 Hz and at 0.45 fs
  { knobs: [1, 1, 1], hz: [39.0625, 156.25, 625, 2500, 10000, top, top, top], q: 50 },
  { knobs: [0, 1, 0], hz: [20, 20, 20, 20, 40, 160, 640, 2560], q: 0.7 },
  // one octave a step around 316 Hz
  { knobs: [0.5, 0.5, 0], hz: [-3.5, -2.5, -1.5, -0.5, 0.5, 1.5, 2.5, 3.5].map((o) => Math.max(20, 20 * Math.sqrt(250) * 2 ** o)), q: 0.7 },
  // outside the knob range: the nearer end
  { knobs: [2, -1, 9], hz: Array<number>(8).fill(5000), q: 50 },
];

describe('the bands of Resonator Bank', () => {
  it.each(TABLE)('knobs $knobs', async ({ knobs, hz, q }) => {
    const [R0, R1, R2] = knobs.map(f2w) as [number, number, number];
    const res = await rig.call(
      '_h_bands',
      { R0, R1, R2, M5: 0, M6: 1, L0: 0, MODE1: 0x10000 },
      { reads: [[OUT / 4, 8]], readRegs: ['R13', 'R14'] },
    );
    expect(res.halt).toBe('breakpoint');
    res.reads[0]!.forEach((w, i) => expect(Math.abs((w2f(w ?? 0) * 48000) / hz[i]! - 1), `band ${i}`).toBeLessThan(2e-5));
    expect(Math.abs(w2f(res.regs.R14! >>> 0) * q - 1), 'Q').toBeLessThan(2e-5);
    // the step ratio that the level is made from
    const spacing = 2 * Math.min(1, Math.max(0, knobs[1]));
    expect(Math.abs(w2f(res.regs.R13! >>> 0) / 2 ** spacing - 1), 'step').toBeLessThan(2e-6);
  });
});
