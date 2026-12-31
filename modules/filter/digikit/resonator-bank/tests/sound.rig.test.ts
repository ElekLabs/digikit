/** Resonator Bank as a whole, through its two entry points on the SHARC-only rig: what it sounds like when knobs hold and move. */
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { FilterRig, PyRandom } from '@digi/sharc-rig-kit';
import { amplitudeAt } from '@digi/signal';
import { filtered, type Band } from '../../../../../sdk/tests/dsp/tpt-reference.ts';

const SPEC = { prefix: 'rbnk', sources: [path.resolve(import.meta.dirname, '../src/dsp/resonator_bank.s')] };
const BLOCK = 32;
type Knobs = [freq: number, sprd: number, q: number];

/** The bands that the knobs stand for, from the table in words (bands.inc) and the level rule. */
function bandsOf([freq, sprd, q]: Knobs): Band[] {
  const u = 2 ** (2 * sprd);
  const Q = 0.7 * (50 / 0.7) ** q;
  const sum = [-3, -2, -1, 0, 1, 2, 3, 4].reduce((a, d) => a + 1 / Math.sqrt(1 + Q * Q * (u ** d - u ** -d) ** 2), 0);
  return Array.from({ length: 8 }, (_, i) => ({
    hz: Math.min(Math.max(20 * 250 ** freq * u ** (i - 3.5), 20), 0.45 * 48000),
    q: Q,
    gain: 1 / sum,
  }));
}

async function play(rig: FilterRig, x: ArrayLike<number>, knobs: Knobs): Promise<number[]> {
  const out: number[] = [];
  for (let at = 0; at < x.length; at += BLOCK) {
    await rig.coef(0, ...knobs);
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

  it('moves a knob by 1 - exp(-1/3) of the way in each block (2 ms) and then arrives exactly', async () => {
    const alpha = 1 - Math.exp(-32 / (48000 * 0.002));
    const from: Knobs = [0.1, 0.2, 0.3];
    const to: Knobs = [0.9, 0.8, 0.7];
    await withRig(async (rig) => {
      const smoothed = async (): Promise<number[]> => (await rig.peek(0)).coef.slice(1, 4);
      await rig.coef(0, ...from);
      // a new filter takes the knobs as they are
      (await smoothed()).forEach((v, i) => expect(Math.abs(v - from[i]!)).toBeLessThan(1e-6));
      for (let n = 1; n <= 8; n++) {
        await rig.coef(0, ...to);
        (await smoothed()).forEach((v, i) => {
          const want = to[i]! - (to[i]! - from[i]!) * (1 - alpha) ** n;
          expect(Math.abs(v - want), `knob ${i}, block ${n}`).toBeLessThan(2e-6);
        });
      }
      for (let n = 0; n < 40; n++) await rig.coef(0, ...to);
      (await smoothed()).forEach((v, i) => expect(v).toBe(Math.fround(to[i]!)));
    });
  });
});
