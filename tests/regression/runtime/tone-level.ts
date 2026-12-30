/**
 * The level of one tone in a stereo capture, over frames `from` to `to`: the mean over windows of `win` frames of the amplitude of the sine of `hz` in the mono mix (a Hann-weighted Goertzel sum per window). A sine of
 * peak `a` at `hz` reads `a`; a silent track reads about 0, and a tone seven semitones away leaks under 1% (the windowing). The windows are read apart because the notes of a track restart their phase: one sum over
 * many notes cancels.
 */
export function toneLevel(pcm: Float32Array, hz: number, from: number, to: number, win = 9600, rate = 48_000): number {
  const w = (2 * Math.PI * hz) / rate;
  let total = 0;
  let windows = 0;
  for (let start = from; start + win <= to; start += win) {
    let re = 0;
    let im = 0;
    let weights = 0;
    for (let k = 0; k < win; k++) {
      const n = start + k;
      const hann = 0.5 * (1 - Math.cos((2 * Math.PI * k) / win));
      const x = (pcm[2 * n]! + pcm[2 * n + 1]!) / 2;
      re += hann * x * Math.cos(w * n);
      im += hann * x * Math.sin(w * n);
      weights += hann;
    }
    total += (2 * Math.hypot(re, im)) / weights;
    windows++;
  }
  if (windows === 0) throw new Error(`no window of ${win} frames in ${from}..${to}`);
  return total / windows;
}

/** The pitch of MIDI note `n`. */
export const noteHz = (n: number): number => 440 * 2 ** ((n - 69) / 12);

/**
 * A track sounds when its level is at least this many times the level of a silent track in the same capture, so the check holds on every device whatever its output gain. Measured on the two devices (sounding / silent level, ratio):
 * 0.040 / 0.000037 (about 1100) and 0.0060 / 0.000021 (about 290).
 */
export const AUDIBLE_RATIO = 100;

/** Whether the tone level `sounding` is above zero and at least `AUDIBLE_RATIO` times `silent`, the loudest of the tracks expected silent in the same capture. A zero `silent` alone never makes a near-zero `sounding` pass. */
export const soundsOver = (sounding: number, silent: number): boolean =>
  sounding > 0 && sounding >= AUDIBLE_RATIO * silent;

/** Whether `level` is within `db` decibels of `peak` (the loudest level of the same capture): `level >= peak * 10^(-db/20)`. For a capture whose silence is exactly zero, where a ratio against the silent level cannot tell a hit from its release tail. */
export const withinDbOfPeak = (level: number, peak: number, db: number): boolean =>
  peak > 0 && level >= peak * 10 ** (-db / 20);
