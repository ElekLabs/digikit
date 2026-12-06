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
