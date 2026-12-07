import { hanning } from './window.ts';
import { FS } from './rate.ts';

/** Amplitude and phase of the component at `f` Hz: a Hann-windowed single-bin projection of `y`, whose first sample is sample number `first`. */
export function projectTone(y: readonly number[], f: number, first = 0, fs = FS): { amplitude: number; phase: number } {
  const n = y.length;
  const w = hanning(n);
  let re = 0;
  let im = 0;
  let ws = 0;
  for (let i = 0; i < n; i++) {
    const a = (-2 * Math.PI * f * (first + i)) / fs;
    re += w[i]! * y[i]! * Math.cos(a);
    im += w[i]! * y[i]! * Math.sin(a);
    ws += w[i]!;
  }
  return { amplitude: (2 * Math.hypot(re, im)) / ws, phase: Math.atan2(im, re) };
}

/** The amplitude of the component of `y` (after `skip` samples) at exactly `f` Hz. */
export const amplitudeAt = (y: readonly number[], f: number, skip = 0, fs = FS): number =>
  projectTone(y.slice(skip), f, 0, fs).amplitude;

/**
 * Amplitude of the sine of `hz` in `x` over frames [from, to): one rectangular-window Fourier bin (Goertzel's sum, phase counted from frame 0
 * of `x`, divided by the window length). Differs from `projectTone`, which Hann-windows the signal and counts the phase from the window's start.
 */
export function toneAmplitude(x: ArrayLike<number>, hz: number, from: number, to: number, rate = FS): number {
  const w = (2 * Math.PI * hz) / rate;
  let re = 0;
  let im = 0;
  const end = Math.min(to, x.length);
  for (let i = Math.max(0, from); i < end; i++) {
    re += x[i]! * Math.cos(w * i);
    im -= x[i]! * Math.sin(w * i);
  }
  return (2 * Math.hypot(re, im)) / Math.max(1, end - from);
}

/** The strongest sine within `spread` (a fraction) of `hz` over frames [from, to), searched in 0.25 Hz steps with `toneAmplitude`: a 0.9 s window resolves about 1 Hz, so a pitch that is off by a few cents would miss a fixed-frequency measurement. */
export function peakTone(
  x: ArrayLike<number>,
  hz: number,
  from: number,
  to: number,
  spread = 0.03,
  rate = FS,
): { hz: number; amp: number } {
  let best = { hz, amp: 0 };
  for (let f = hz * (1 - spread); f <= hz * (1 + spread); f += 0.25) {
    const amp = toneAmplitude(x, f, from, to, rate);
    if (amp > best.amp) best = { hz: f, amp };
  }
  return best;
}
