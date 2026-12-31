/**
 * Resonator Bank in double precision, for the tests: the knob table and the level rule (README.md, src/dsp/bands.inc), the
 * knob movement in words, and TPT bandpass bands in direct form. It shares no code and no loop schedule with the kernel.
 */
import type { Band } from '../../../../../sdk/tests/dsp/tpt-reference.ts';

const FS = 48000;
const BLOCK = 32;
export type Knobs = [freq: number, sprd: number, q: number];

/** The bands that knob values stand for. `gain` is the gain of one band at its centre. */
export function bandsOf([freq, sprd, q]: Knobs): Band[] {
  const u = 2 ** (2 * sprd);
  const Q = 0.7 * (50 / 0.7) ** q;
  const sum = [-3, -2, -1, 0, 1, 2, 3, 4].reduce((a, d) => a + 1 / Math.sqrt(1 + Q * Q * (u ** d - u ** -d) ** 2), 0);
  return Array.from({ length: 8 }, (_, i) => ({
    hz: Math.min(Math.max(20 * 250 ** freq * u ** (i - 3.5), 20), 0.45 * FS),
    q: Q,
    gain: 1 / sum,
  }));
}

/**
 * A knob that follows its target with a pole of 2 ms, one step each block. It arrives exactly when the rest is at most 1/4096
 * of the largest distance since the last arrival.
 */
class Knob {
  private value: number | null = null;
  private near = 0;

  next(target: number, start: boolean): number {
    if (start || this.value === null) this.value = target;
    const d = target - this.value;
    this.near = Math.max(this.near, Math.abs(d) / 4096);
    this.value += (1 - Math.exp(-BLOCK / (FS * 0.002))) * d;
    if (Math.abs(target - this.value) <= this.near) {
      this.value = target;
      this.near = 0;
    }
    return this.value;
  }
}

/**
 * `x` through the bank, from rest, with the knobs of `knobsAt` for each block. The level of a band (gain / Q) scales its
 * input, so what rings in a band keeps its level when Q or SPRD changes.
 */
export function bankReference(x: ArrayLike<number>, knobsAt: (block: number) => Knobs): number[] {
  const smoothed = [new Knob(), new Knob(), new Knob()];
  const state = Array.from({ length: 8 }, () => ({ ic1: 0, ic2: 0 }));
  const y = Array<number>(x.length).fill(0);
  for (let block = 0; block * BLOCK < x.length; block++) {
    const knobs = knobsAt(block).map((v, i) => smoothed[i]!.next(Math.fround(v), false)) as Knobs;
    bandsOf(knobs).forEach(({ hz, q, gain }, i) => {
      const g = Math.tan((Math.PI * hz) / FS);
      const a1 = 1 / (1 + g * (g + 1 / q));
      const s = state[i]!;
      for (let n = block * BLOCK; n < (block + 1) * BLOCK; n++) {
        const v3 = (gain / q) * x[n]! - s.ic2;
        const v1 = a1 * s.ic1 + g * a1 * v3;
        const v2 = s.ic2 + g * a1 * s.ic1 + g * g * a1 * v3;
        s.ic1 = 2 * v1 - s.ic1;
        s.ic2 = 2 * v2 - s.ic2;
        y[n] = y[n]! + v1;
      }
    });
  }
  return y;
}
