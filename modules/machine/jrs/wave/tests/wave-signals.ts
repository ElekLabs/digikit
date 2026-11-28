import { RATE } from './wave-support.ts';

// The signals of the device-test build's WAVE tests: the files they load and the measures of a capture.

/** A mono PCM16 48 kHz WAV of `samples`. */
export function wav(samples: number[]): Uint8Array {
  const pcm = Buffer.alloc(samples.length * 2);
  samples.forEach((v, i) => pcm.writeInt16LE(Math.max(-32768, Math.min(32767, Math.round(v))), i * 2));
  const h = Buffer.alloc(44);
  h.write('RIFF', 0);
  h.writeUInt32LE(36 + pcm.length, 4);
  h.write('WAVEfmt ', 8);
  h.writeUInt32LE(16, 16);
  h.writeUInt16LE(1, 20);
  h.writeUInt16LE(1, 22);
  h.writeUInt32LE(RATE, 24);
  h.writeUInt32LE(RATE * 2, 28);
  h.writeUInt16LE(2, 32);
  h.writeUInt16LE(16, 34);
  h.write('data', 36);
  h.writeUInt32LE(pcm.length, 40);
  return Uint8Array.from(Buffer.concat([h, pcm]));
}

/** A standard wavetable file: 16 frames of 2048 samples, a saw of 2 + 4 j harmonics in frame j, at 12000. */
export const standardTable = (): number[] =>
  Array.from({ length: 16 * 2048 }, (_, n) => {
    const [j, i] = [Math.floor(n / 2048), n % 2048];
    let v = 0;
    for (let h = 1; h <= 2 + 4 * j; h++) v += Math.sin((2 * Math.PI * h * i) / 2048) / h;
    return 12000 * v;
  });

/** A raw table of `frames` frames of one sine cycle each, at 12000. */
export const sineTable = (frames: number): number[] =>
  Array.from({ length: frames * 2048 }, (_, n) => 12000 * Math.sin((2 * Math.PI * (n % 2048)) / 2048));

/** Hann-windowed amplitude of the component at `hz`. */
export function amplitude(x: Float32Array, hz: number, from: number, to: number): number {
  let [re, im, ws] = [0, 0, 0];
  for (let i = from; i < to; i++) {
    const w = 0.5 - 0.5 * Math.cos((2 * Math.PI * (i - from)) / (to - from));
    re += w * x[i]! * Math.cos((2 * Math.PI * hz * i) / RATE);
    im += w * x[i]! * Math.sin((2 * Math.PI * hz * i) / RATE);
    ws += w;
  }
  return (2 * Math.hypot(re, im)) / ws;
}

/** The pitch of a steady tone: the period that correlates best between 50 Hz and 2 kHz, refined by a parabola. */
export function pitch(x: Float32Array, from: number): number {
  const n = 8192;
  const corr = (lag: number): number => {
    let s = 0;
    for (let i = 0; i < n; i++) s += x[from + i]! * x[from + i + lag]!;
    return s;
  };
  let [best, at] = [-Infinity, 0];
  for (let lag = 24; lag <= 960; lag++) {
    const c = corr(lag);
    if (c > best * 1.02 || (c > best && lag < at + 4)) [best, at] = [c, lag];
  }
  const [a, b, c] = [corr(at - 1), corr(at), corr(at + 1)];
  return RATE / (at + (0.5 * (a - c)) / (a - 2 * b + c));
}

/** The largest step between two samples in [from, to). */
export function maxStep(x: Float32Array, from: number, to: number): number {
  let m = 0;
  for (let i = Math.max(1, from); i < Math.min(to, x.length); i++) m = Math.max(m, Math.abs(x[i]! - x[i - 1]!));
  return m;
}
