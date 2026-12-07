import { mean } from './level.ts';
import { hanning } from './window.ts';
import { fft } from './fft.ts';
import { FS } from './rate.ts';

/** Fractional sample positions of the upward zero crossings (negative before, non-negative after), by linear interpolation. */
export function upwardCrossings(x: readonly number[]): number[] {
  const t: number[] = [];
  for (let i = 0; i + 1 < x.length; i++) if (x[i]! < 0 && x[i + 1]! >= 0) t.push(i + -x[i]! / (x[i + 1]! - x[i]!));
  return t;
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

/** Slope of the least-squares line through (k, t[k]). */
export function lineSlope(t: readonly number[]): number {
  const n = t.length;
  const mk = (n - 1) / 2;
  const mt = mean(t);
  let num = 0;
  let den = 0;
  t.forEach((v, k) => {
    num += (k - mk) * (v - mt);
    den += (k - mk) ** 2;
  });
  return num / den;
}

/** Frequency of a clean periodic signal from the first and last upward crossing (needs three crossings). */
export function pitchByCrossings(x: readonly number[], fs = FS): number {
  const t = upwardCrossings(x);
  if (t.length < 3) throw new Error('fewer than two periods');
  return (fs * (t.length - 1)) / (t.at(-1)! - t[0]!);
}

/**
 * Frequency of the fundamental of a harmonic signal: a band-pass around `guess` (Hann window, FFT, keep 0.7 to 1.3 times the guess), the
 * middle 80 % of the result, then a least-squares fit of the upward crossings against their index (the slope is the period).
 */
export function pitchByBandpass(y: readonly number[], guess: number, fs = FS): number {
  const n = y.length;
  const w = hanning(n);
  const [re, im] = fft(
    y.map((v, i) => v * w[i]!),
    Array.from<number>({ length: n }).fill(0),
  );
  const keep = (k: number) => {
    const f = (Math.min(k, n - k) * fs) / n;
    return f >= 0.7 * guess && f <= 1.3 * guess;
  };
  const [xr] = fft(
    re.map((v, k) => (keep(k) ? v : 0)),
    im.map((v, k) => (keep(k) ? v : 0)),
    true,
  );
  const x = xr.map((v) => v / n).slice(Math.floor(n / 10), n - Math.floor(n / 10));
  const t = upwardCrossings(x);
  if (t.length < 3) throw new Error('fewer than two periods in the band');
  return fs / lineSlope(t);
}
