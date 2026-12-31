/** The reference for the filter tests: TPT state-variable bandpass bands in double precision, direct form (not the kernel's loop). */
const FS = 48000;

export interface Band {
  hz: number;
  q: number;
  /** the gain at the centre */
  gain: number;
}

export interface Coefs {
  ka1: number;
  e1: number;
  a2d: number;
  ka2: number;
  a3d: number;
}

/** The coefficients of one band as sdk/dsp/filter/svf_coefs.inc defines them. */
export function coefsOf({ hz, q, gain }: Band): Coefs {
  const g = Math.tan((Math.PI * hz) / FS);
  const k = 1 / q;
  const a1 = 1 / (1 + g * (g + k));
  return { ka1: gain * k * a1, e1: 2 * a1 - 1, a2d: 2 * g * a1, ka2: gain * k * a1 * g, a3d: 2 * g * g * a1 };
}

/** The sum of the bands over `x`, from rest. */
export function filtered(bands: readonly Band[], x: ArrayLike<number>): number[] {
  const y = Array<number>(x.length).fill(0);
  for (const { hz, q, gain } of bands) {
    const g = Math.tan((Math.PI * hz) / FS);
    const k = 1 / q;
    const a1 = 1 / (1 + g * (g + k));
    let ic1 = 0;
    let ic2 = 0;
    for (let n = 0; n < x.length; n++) {
      const v3 = x[n]! - ic2;
      const v1 = a1 * ic1 + g * a1 * v3;
      const v2 = ic2 + g * a1 * ic1 + g * g * a1 * v3;
      ic1 = 2 * v1 - ic1;
      ic2 = 2 * v2 - ic2;
      y[n] = y[n]! + gain * k * v1;
    }
  }
  return y;
}
