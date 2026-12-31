/** The numbers of a signal that a pin and a report keep: the level of each block and 64 log-spaced band levels. */
import { FS, blockRms, fft, hanning, peak } from '@digi/signal';

export const BLOCK = 32;
export const BANDS = 64;
const BAND_LO = 40; // Hz
const BAND_HI = 22000;
export const BAND_WINDOW_FRAMES = 65536;
const FFT_SIZE = BAND_WINDOW_FRAMES;
const FLOOR_DB = -200;

export interface Fingerprint {
  version: 1;
  rate: number;
  samples: number;
  block: number;
  peak: number;
  /** first sample with |x| > 1e-6, or -1 */
  onset: number;
  /** RMS of each block of `block` samples (6 significant digits) */
  rms: number[];
  /** the centre frequencies of the bands, Hz (2 digits) */
  bandHz: number[];
  /** the power of each band in dB re full scale (2 decimals) */
  bandDb: number[];
}

const sig = (v: number, digits = 6): number => Number(v.toPrecision(digits));
const dec = (v: number, d = 2): number => Number(v.toFixed(d));
const db10 = (p: number): number => (p > 1e-20 ? Math.max(FLOOR_DB, 10 * Math.log10(p)) : FLOOR_DB);

export function bandEdges(): number[] {
  const r = (BAND_HI / BAND_LO) ** (1 / BANDS);
  return Array.from({ length: BANDS + 1 }, (_, i) => BAND_LO * r ** i);
}

/** The centre frequencies of the bands, Hz (1 decimal). */
export function bandHz(): number[] {
  const edges = bandEdges();
  return edges.slice(0, BANDS).map((lo, i) => dec(Math.sqrt(lo * edges[i + 1]!), 1));
}

/** Band powers of the Hann-windowed signal (zero padded to 65536 points), in dB. */
export function bandLevels(x: readonly number[], rate = FS): number[] {
  const n = Math.min(x.length, FFT_SIZE);
  const w = hanning(n);
  const norm = w.reduce((s, v) => s + v * v, 0) || 1;
  const re = Array.from<number>({ length: FFT_SIZE }).fill(0);
  for (let i = 0; i < n; i++) re[i] = x[i]! * w[i]!;
  const [r, im] = fft(re, Array.from<number>({ length: FFT_SIZE }).fill(0));
  const edges = bandEdges();
  const power = Array.from<number>({ length: BANDS }).fill(0);
  for (let k = 1; k < FFT_SIZE / 2; k++) {
    const f = (k * rate) / FFT_SIZE;
    if (f < edges[0]! || f >= edges[BANDS]!) continue;
    let b = Math.floor(Math.log(f / BAND_LO) / Math.log(edges[1]! / edges[0]!));
    b = Math.min(BANDS - 1, Math.max(0, b));
    power[b]! += (2 * (r[k]! ** 2 + im[k]! ** 2)) / (norm * FFT_SIZE);
  }
  return power.map(db10);
}

export function fingerprint(x: readonly number[], rate = FS): Fingerprint {
  return {
    version: 1,
    rate,
    samples: x.length,
    block: BLOCK,
    peak: sig(peak(x)),
    onset: x.findIndex((v) => Math.abs(v) > 1e-6),
    rms: blockRms(x, BLOCK).map((v) => sig(v)),
    bandHz: bandHz(),
    bandDb: bandLevels(x, rate).map((v) => dec(v)),
  };
}
