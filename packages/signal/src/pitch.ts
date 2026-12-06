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
