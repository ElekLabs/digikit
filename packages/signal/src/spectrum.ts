import { dbfs } from './level.ts';

/** The frequency (Hz) at `fraction` (0 to 1) of a logarithmic axis from `minFrequency` up to the Nyquist frequency of `rate`. */
export function frequencyAt(fraction: number, rate: number, minFrequency = 20): number {
  return minFrequency * (rate / (2 * minFrequency)) ** fraction;
}

/** The last index in [first, last] where the signal rises through zero (negative before, non-negative at it), or -1. */
export function risingEdge(samples: ArrayLike<number>, first: number, last: number): number {
  for (let index = last; index >= first; index--) {
    if (samples[index - 1]! < 0 && samples[index]! >= 0) return index;
  }
  return -1;
}

// Select a prominent periodic peak. A lower peak can supersede the dominant one when
// both are strong enough and separated by an integer harmonic.
export function estimateFundamental(magnitudes: Float32Array, rate: number, fftSize: number, minCycles: number) {
  const binHz = rate / fftSize;
  const last = magnitudes.length - 2;
  let strongest = 1;
  let power = 0;
  for (let bin = 1; bin <= last; bin++) {
    const magnitude = magnitudes[bin]!;
    power += magnitude * magnitude;
    if (magnitude > magnitudes[strongest]!) strongest = bin;
  }
  const peak = magnitudes[strongest]!;
  if (strongest < minCycles || peak < 0.001 || peak * peak < power * 0.12) return null;

  const interpolate = (bin: number) => {
    const before = Math.log(Math.max(1e-12, magnitudes[bin - 1]!));
    const center = Math.log(Math.max(1e-12, magnitudes[bin]!));
    const after = Math.log(Math.max(1e-12, magnitudes[bin + 1]!));
    const curvature = before - 2 * center + after;
    const offset = curvature < 0 ? (0.5 * (before - after)) / curvature : 0;
    return bin + Math.max(-0.5, Math.min(0.5, offset));
  };

  const dominant = interpolate(strongest);
  if (dominant < minCycles) return null;
  for (let bin = minCycles; bin <= strongest / 2 + 1; bin++) {
    if (
      magnitudes[bin]! < peak * 0.15 ||
      magnitudes[bin]! <= magnitudes[bin - 1]! ||
      magnitudes[bin]! < magnitudes[bin + 1]!
    )
      continue;
    const candidate = interpolate(bin);
    const harmonic = Math.round(dominant / candidate);
    if (candidate >= minCycles && harmonic >= 2 && harmonic <= 8 && Math.abs(dominant - harmonic * candidate) <= 1)
      return candidate * binHz;
  }
  return dominant * binHz;
}

/** `points` values of a magnitude spectrum of `fftSize` points on the logarithmic axis of `frequencyAt`, in dBFS, not below `floor`; a plot point keeps the peak of the bins it covers. */
export function logSpectrum(magnitudes: Float32Array, rate: number, fftSize: number, points: number, floor: number) {
  const display = new Float32Array(points);
  const binHz = rate / fftSize;
  for (let point = 0; point < display.length; point++) {
    const axis = point / (display.length - 1);
    const bin = frequencyAt(axis, rate) / binHz;
    const lower = Math.floor(bin);
    let magnitude =
      magnitudes[lower]! + ((magnitudes[lower + 1] ?? magnitudes[lower]!) - magnitudes[lower]!) * (bin - lower);
    // Preserve narrow peaks when a plot point covers several high-frequency bins.
    const half = 0.5 / (display.length - 1);
    const first = Math.ceil(frequencyAt(Math.max(0, axis - half), rate) / binHz);
    const last = Math.floor(frequencyAt(Math.min(1, axis + half), rate) / binHz);
    for (let covered = first; covered <= last; covered++) magnitude = Math.max(magnitude, magnitudes[covered]!);
    display[point] = Math.max(floor, dbfs(magnitude));
  }
  return display;
}
