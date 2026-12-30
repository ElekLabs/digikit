import { clickFrames, clicks, pcmWav, pulseWidth } from './shot-signals.ts';

// The start of a played sample, measured on the captured output. The file is a train of 64-frame pulses (the first at file frame 0, the next at 100, then spaced out).
// The pulse at frame 0 is a constant level over the first 64 frames; a start k frames late cuts k frames off it, and the later pulses of the same capture are the reference.

/** Pulse width of the start fixtures, in frames. */
export const PULSE = 64;
/** Frames of the start fixtures. */
export const START_FRAMES = 24000;
/** Pulse starts of the left (or only) plane. */
export const START_LEFT = [0, 100, 200, 400, 800, 1600, 4800, 9600, 14400, 19200];
/** Pulse starts of the right plane of a stereo fixture: different from the left. */
export const START_RIGHT = [0, 2400, 7200, 12000];

export const startMono = (): Uint8Array => pcmWav(48000, [clicks(START_FRAMES, START_LEFT, PULSE)]);
export const startStereo = (): Uint8Array => pcmWav(48000, [clicks(START_FRAMES, START_LEFT, PULSE), clicks(START_FRAMES, START_RIGHT, PULSE, 20000)]);

export interface StartChannel {
  /** Detected pulse starts relative to the file frame 0 implied by the last pulse (so 0 means the pulse sits in place). */
  starts: number[];
  widths: number[];
  /** Offset of the first detected pulse from its file position: 0, or the frames lost at the start. */
  firstLate: number;
  /** Absolute capture frame of file frame 0, from the last pulse. */
  origin: number;
  /** Mean of |x| per 4 frames over the first 64 frames from the origin, divided by the plateau of a later pulse. */
  level: number[];
  /** Peak |x| from 480 frames after the file's end up to 9600 frames after it. */
  tail: number;
  peak: number;
}

/** `x` from capture frame `from`: pulses at `want` (file frames) of `PULSE` frames. */
export function startChannel(x: ArrayLike<number>, want: number[], from: number): StartChannel {
  let peak = 0;
  for (let i = from; i < x.length; i++) peak = Math.max(peak, Math.abs(x[i]!));
  const found = clickFrames(x, peak / 2, 64, from);
  const last = found.length - 1;
  const origin = found[last]! - want[want.length - 1]!;
  const kept = want.slice(want.length - found.length);
  const widths = found.map((s) => pulseWidth(x, s, peak / 2));
  const mean = (a: number, n: number) => {
    let s = 0;
    for (let i = 0; i < n; i++) s += Math.abs(x[a + i]!);
    return s / n;
  };
  const plateau = mean(origin + 4800 + 8, 48);
  const level = Array.from({ length: 16 }, (_, k) => +(mean(origin + 4 * k, 4) / plateau).toFixed(3));
  let tail = 0;
  for (let i = origin + START_FRAMES + 480; i < Math.min(x.length, origin + START_FRAMES + 9600); i++) tail = Math.max(tail, Math.abs(x[i]!));
  return {
    starts: found.map((s) => s - origin),
    widths,
    firstLate: found[0]! - origin - kept[0]!,
    origin,
    level,
    tail: +tail.toFixed(5),
    peak: +peak.toFixed(5),
  };
}
