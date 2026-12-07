import { dbfs } from './level.ts';

/** The frequency (Hz) at `fraction` (0 to 1) of a logarithmic axis from `minFrequency` up to the Nyquist frequency of `rate`. */
export function frequencyAt(fraction: number, rate: number, minFrequency = 20): number {
  return minFrequency * (rate / (2 * minFrequency)) ** fraction;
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
