// What a SHOT loop must sound like, from the rule itself and not from any voice, and how far a capture is from it. The frames of the loop and of the fade are those of
// <dk/sample/loop_piece.h>, the frame of a knob word that of shot_voice.h, and the curve of the fade is equal power as sdk/dsp/sample/loop_curve.inc states it.

export interface LoopNote {
  /** The sample, at any place between its frames. */
  source: (frame: number) => number;
  frames: number;
  /** The LOOP, END and XFD words; START is 0, and END is the last word unless given. */
  loop: number;
  end?: number;
  xfd: number;
  /** Source frames for each output frame. */
  step: number;
}

const SPAN = 0x7f00;
const BEND = 4 * (Math.SQRT1_2 - 0.5);

/** The ideal output frame `n` of a forward loop. */
export function idealFrame(note: LoopNote, n: number): number {
  const first = Math.round((note.frames * note.loop) / SPAN);
  const end = Math.round((note.frames * (note.end ?? SPAN)) / SPAN);
  const length = end - first;
  const fade = Math.min(Math.floor((Math.floor(length / 2) * Math.min(note.xfd, SPAN)) / SPAN), first);
  let at = n * note.step;
  if (at >= end) at = first + ((at - end) % length);
  if (at < end - fade || !fade) return note.source(at);
  const t = (at - (end - fade)) / fade;
  return (1 - t + BEND * t * (1 - t)) * note.source(at) + (t + BEND * t * (1 - t)) * note.source(at - length);
}

/** A test signal: two tones under a rising level, so that no stretch of it is like another. */
export const tones = (rate: number, frames: number, low: number, high: number) => (frame: number) =>
  (0.25 + (0.2 * frame) / frames) * Math.sin((2 * Math.PI * low * frame) / rate) + 0.12 * Math.sin((2 * Math.PI * high * frame) / rate);

const TAPS = 16;
/** How far the delay of the chain may lie from the onset read off the capture, early or late. */
const REACH = 256;

/** `x` with nothing left above `cut` of the output rate (a windowed sinc of 129 taps). */
function lowPass(x: ArrayLike<number>, cut: number): Float64Array {
  const half = 64;
  const h = Array.from({ length: 2 * half + 1 }, (_, i) => {
    const d = i - half;
    return (d ? Math.sin(2 * Math.PI * cut * d) / (Math.PI * d) : 2 * cut) * (0.54 + 0.46 * Math.cos((Math.PI * d) / half));
  });
  return Float64Array.from({ length: x.length }, (_, n) => h.reduce((sum, v, i) => sum + v * (x[n + i - half] ?? 0), 0));
}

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
 * How far `got` (from output frame `onset`, `frames` long) is from the ideal note. Everything behind the voice (filter, amp, level, delay) is linear and does not change
 * over the note: one filter of 16 taps, fitted over a second of the first pass, stands for it, and every 20 ms window is judged against that. A block that repeats, a
 * gap or a wrong place in the sample leaves an error near 0 dB. `cut` judges only what lies below that part of the output rate: noise read above its own pitch is as
 * good as the reader above there, so a note of noise is judged on its place with a cut.
 */
export function distance(captured: Float32Array, onset: number, frames: number, note: LoopNote, { cut, from: judged = 480 }: { cut?: number; from?: number } = {}): Distance {
  const whole = Float64Array.from({ length: frames + 2 * REACH }, (_, i) => (i < REACH ? 0 : idealFrame(note, i - REACH)));
  const ideal = cut ? lowPass(whole, cut) : whole;
  const got = cut ? lowPass(captured.subarray(0, onset + frames + 64), cut) : captured;
  const row = (n: number, delay: number, k: number) => ideal[n - delay - k + REACH] ?? 0;
  const [from, to] = [Math.max(4800, judged), Math.max(4800, judged) + 48000];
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
  for (let w = judged; w + 960 <= frames; w += 960) {
    let error = 0;
    for (let n = w; n < w + 960; n++) {
      const want = taps.reduce((s, h, k) => s + h * row(n, delay, k), 0);
      error += (got[onset + n]! - want) ** 2 / 960;
    }
    const db = 10 * Math.log10(error / Math.max(level, 1e-12));
    if (db > worst.worst) worst = { worst: db, at: w };
  }
  return worst;
}
