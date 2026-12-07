/** The largest magnitude of the samples (0 for none). */
export const peak = (x: ArrayLike<number>): number => {
  let m = 0;
  for (let i = 0; i < x.length; i++) m = Math.max(m, Math.abs(x[i]!));
  return m;
};

/** The largest magnitude of the first `n` samples each multiplied by `scale` (the peak of the signal as a gain would leave it). */
export const peakScaled = (x: ArrayLike<number>, n: number, scale: number): number => {
  let m = 0;
  for (let i = 0; i < n; i++) m = Math.max(m, Math.abs(scale * x[i]!));
  return m;
};

/**
 * The largest magnitude of `x[from..to)` with the window clipped to the signal; a window outside it reads 0. Differs from `peakWithin`, which
 * throws for a window outside the signal.
 */
export const peakBetween = (x: ArrayLike<number>, from: number, to: number): number => {
  let p = 0;
  for (let i = Math.max(0, from); i < Math.min(x.length, to); i++) p = Math.max(p, Math.abs(x[i]!));
  return p;
};

/**
 * The largest magnitude of `x[from..to)`; a window outside the signal is an error (an empty window would read as silence). Differs from
 * `peakBetween`, which clips the window.
 */
export const peakWithin = (x: ArrayLike<number>, from: number, to: number): number => {
  if (from < 0 || to > x.length || to <= from)
    throw new Error(`window ${from}..${to} is outside the PCM of ${x.length} samples`);
  let p = 0;
  for (let i = from; i < to; i++) p = Math.max(p, Math.abs(x[i]!));
  return p;
};

export const mean = (x: readonly number[]): number => x.reduce((s, v) => s + v, 0) / x.length;

/** The root mean square of the first `n` samples (all by default; NaN for none). */
export const rms = (x: ArrayLike<number>, n = x.length): number => {
  let sum = 0;
  for (let i = 0; i < n; i++) sum += x[i]! * x[i]!;
  return Math.sqrt(sum / n);
};

/** RMS of each full window of `win` samples (a trailing partial window, and a window that ends exactly at the end of the signal, are left out). */
export function windowRms(samples: ArrayLike<number>, win = 4800): number[] {
  const out: number[] = [];
  for (let i = 0; i + win < samples.length; i += win) {
    let sum = 0;
    for (let k = i; k < i + win; k++) sum += samples[k]! * samples[k]!;
    out.push(Math.sqrt(sum / win));
  }
  return out;
}

/** Decibels full scale of a linear magnitude; -Infinity for zero or less. */
export function dbfs(value: number): number {
  return value > 0 ? 20 * Math.log10(value) : -Infinity;
}

/** The largest |a - b| over the shorter length; Infinity when the lengths differ (a missing sample is a difference). */
export function maxAbsDiff(a: readonly number[], b: readonly number[]): number {
  if (a.length !== b.length) return Number.POSITIVE_INFINITY;
  return a.reduce((m, v, i) => Math.max(m, Math.abs(v - b[i]!)), 0);
}
