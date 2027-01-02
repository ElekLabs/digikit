// How far a capture of a note is from its ideal signal, when the chain behind the voice is not known.

const TAPS = 16;
/** How far the delay of the chain may lie from the onset read off the capture, early or late. */
const REACH = 256;
/** 20 ms at 48 kHz. */
const WINDOW = 960;

/** Solves a symmetric positive system in place. */
function solve(a: number[][], b: number[]): number[] {
  const n = b.length;
  for (let c = 0; c < n; c++)
    for (let r = c + 1; r < n; r++) {
      const f = a[r]![c]! / a[c]![c]!;
      for (let k = c; k < n; k++) a[r]![k]! -= f * a[c]![k]!;
      b[r]! -= f * b[c]!;
    }
  const x = Array.from({ length: n }, () => 0);
  for (let r = n - 1; r >= 0; r--) x[r] = (b[r]! - a[r]!.slice(r + 1).reduce((s, v, k) => s + v * x[r + 1 + k]!, 0)) / a[r]![r]!;
  return x;
}

export interface Distance {
  /** The error of the worst 20 ms against the mean level of the whole capture, in dB. */
  worst: number;
  /** The output frame, counted from the start of the note, where that window begins. */
  at: number;
}

/**
 * How far `got` (from output frame `onset`, `frames` long) is from `ideal`, the note's output frame `n`. Everything behind the voice (filter, amp, level, delay) is
 * linear and does not change over the note: one filter of 16 taps, fitted over `fit` frames from frame `from` (not before the first tenth of a second), stands for it, and every 20 ms window from there on is
 * judged against that. A block that repeats, a gap or a wrong place in the sample leaves an error near 0 dB.
 */
export function distance(got: Float32Array, onset: number, frames: number, ideal: (n: number) => number, { from: judged = 480, fit = 48000 }: { from?: number; fit?: number } = {}): Distance {
  const whole = Float64Array.from({ length: frames + 2 * REACH }, (_, i) => (i < REACH ? 0 : ideal(i - REACH)));
  const row = (n: number, delay: number, k: number) => whole[n - delay - k + REACH] ?? 0;
  const [from, to] = [Math.max(4800, judged), Math.max(4800, judged) + fit];
  let best: { delay: number; taps: number[]; error: number } | undefined;
  for (let delay = -192; delay <= 32; delay++) {
    const a = Array.from({ length: TAPS }, () => Array.from({ length: TAPS }, () => 0));
    const b = Array.from({ length: TAPS }, () => 0);
    for (let n = from; n < to; n += 3)
      for (let i = 0; i < TAPS; i++) {
        const x = row(n, delay, i);
        b[i]! += x * got[onset + n]!;
        for (let j = 0; j < TAPS; j++) a[i]![j]! += x * row(n, delay, j);
      }
    const ridge = 1e-9 * a.reduce((s, r, i) => s + r[i]!, 0);
    for (let i = 0; i < TAPS; i++) a[i]![i]! += ridge;
    const taps = solve(a, b);
    let error = 0;
    for (let n = from; n < to; n += 7) error += (got[onset + n]! - taps.reduce((s, h, k) => s + h * row(n, delay, k), 0)) ** 2;
    if (!best || error < best.error) best = { delay, taps, error };
  }
  const { delay, taps } = best!;
  let level = 0;
  for (let n = 0; n < frames; n++) level += got[onset + n]! ** 2 / frames;
  let worst: Distance = { worst: -Infinity, at: 0 };
  // the first windows hold the attack of the amp
  for (let w = judged; w + WINDOW <= frames; w += WINDOW) {
    let error = 0;
    for (let n = w; n < w + WINDOW; n++) {
      const want = taps.reduce((s, h, k) => s + h * row(n, delay, k), 0);
      error += (got[onset + n]! - want) ** 2 / WINDOW;
    }
    const db = 10 * Math.log10(error / Math.max(level, 1e-12));
    if (db > worst.worst) worst = { worst: db, at: w };
  }
  return worst;
}
