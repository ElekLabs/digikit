/** Resonator Bank as a whole, through its two entry points on the SHARC-only rig: what it sounds like when knobs hold and move. */
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { FilterRig, PyRandom } from '@digi/sharc-rig-kit';
import { amplitudeAt } from '@digi/signal';
import { filtered } from '../../../../../sdk/tests/dsp/tpt-reference.ts';
import { bandsOf, bankReference, type Knobs } from './bank-reference.ts';

const SPEC = { prefix: 'rbnk', sources: [path.resolve(import.meta.dirname, '../src/dsp/resonator_bank.s')] };
const BLOCK = 32;
const FREQ_105_HZ = Math.log(105 / 20) / Math.log(250);
async function play(rig: FilterRig, x: ArrayLike<number>, knobsAt: Knobs | ((block: number) => Knobs)): Promise<number[]> {
  const out: number[] = [];
  for (let at = 0; at < x.length; at += BLOCK) {
    await rig.coef(0, ...(typeof knobsAt === 'function' ? knobsAt(at / BLOCK) : knobsAt));
    out.push(...(await rig.process(0, 0, Array.from({ length: BLOCK }, (_, n) => x[at + n]!))).samples);
  }
  return out;
}

async function withRig<T>(run: (rig: FilterRig) => Promise<T>): Promise<T> {
  const rig = await FilterRig.open(SPEC);
  try {
    return await run(rig);
  } finally {
    await rig.close();
  }
}

// float32 against double precision, with the knobs moving
const TOLERANCE = 2e-4;

describe('Resonator Bank on the rig', () => {
  it.each([
    [0.45, 0.15, 0.4],
    [0.6, 0.5, 0.3],
    [0.5, 0, 0.6],
    [1, 0.4, 0.9],
  ] as Knobs[])('follows the double-precision filter at knobs %f %f %f', async (...knobs: Knobs) => {
    const g = new PyRandom(7);
    const x = Array.from({ length: 256 * BLOCK }, () => Math.fround(g.uniform(-0.3, 0.3)));
    const out = await withRig((rig) => play(rig, x, knobs));
    const want = filtered(bandsOf(knobs), x);
    expect(Math.max(...out.map((v, n) => Math.abs(v - want[n]!)))).toBeLessThan(5e-5);
  });

  it('keeps the gain at a band centre near 1 or below, and lets bands that wait together add', async () => {
    for (const [knobs, lo, hi] of [
      [[0.5, 0, 0.6], 0.99, 1.01],
      [[0.55, 0.5, 0.6], 0.7, 1.05],
      [[0.6, 0.6, 0.8], 0.7, 1.05],
      // three bands wait at 20 Hz here
      [[0.3, 1, 0.6], 1.5, 2.5],
    ] as [Knobs, number, number][]) {
      let top = 0;
      for (const { hz } of bandsOf(knobs)) {
        const x = Array.from({ length: 384 * BLOCK }, (_, n) => 0.5 * Math.sin((2 * Math.PI * hz * n) / 48000));
        top = Math.max(top, amplitudeAt(await withRig((rig) => play(rig, x, knobs)), hz, 8192) / 0.5);
      }
      expect(top, `knobs ${knobs}`).toBeGreaterThan(lo);
      expect(top, `knobs ${knobs}`).toBeLessThan(hi);
    }
  }, 600_000);

  it('follows the double-precision bank while all knobs jump', async () => {
    const g = new PyRandom(31);
    const jumps = Array.from({ length: 120 }, () => [g.uniform(0, 1), g.uniform(0, 1), g.uniform(0, 1)] as Knobs);
    const knobsAt = (block: number): Knobs => jumps[Math.floor(block / 12)]!;
    const x = Array.from({ length: jumps.length * 12 * BLOCK }, () => Math.fround(g.uniform(-0.3, 0.3)));
    const out = await withRig((rig) => play(rig, x, knobsAt));
    const want = bankReference(x, knobsAt);
    expect(Math.max(...out.map((v, n) => Math.abs(v - want[n]!)))).toBeLessThan(TOLERANCE);
  }, 600_000);

  it('does not get louder when Q drops on a ringing resonance', async () => {
    const x = Array.from({ length: 900 * BLOCK }, (_, n) => 0.5 * Math.sin((2 * Math.PI * 105 * n) / 48000));
    const out = await withRig((rig) => play(rig, x, (block) => [FREQ_105_HZ, 0, block < 750 ? 1 : 0]));
    const peak = (from: number, to: number): number => Math.max(...out.slice(from * BLOCK, to * BLOCK).map(Math.abs));
    expect(peak(700, 750), 'the resonance built up').toBeGreaterThan(0.45);
    expect(peak(750, 900), 'after the drop').toBeLessThan(0.55);
  }, 600_000);
});
