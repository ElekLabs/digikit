// What a SHOT loop must sound like, from the rule itself and not from any voice. The frames of the loop and of the fade are those of
// <dk/sample/loop_piece.h>, the frame of a knob word that of shot_voice.h, and the curve of the fade is equal power as sdk/dsp/sample/loop_curve.inc states it.

export interface LoopNote {
  /** The sample, at any place between its frames. */
  source: (frame: number) => number;
  frames: number;
  /** The LOOP and XFD words; START is 0 and END is the last word. */
  loop: number;
  xfd: number;
  /** Source frames for each output frame. */
  step: number;
}

const SPAN = 0x7f00;
const BEND = 4 * (Math.SQRT1_2 - 0.5);

/** A loop in frames, by the rule of <dk/sample/loop_piece.h>. */
export interface Loop {
  first: number;
  end: number;
  fade: number;
  reverse: boolean;
}

/** The loop of the words START 0, END, LOOP and XFD on a sample of `frames` frames (long loops: the shortest length of a loop is no matter). */
export function loopOf(frames: number, words: { end?: number; loop: number; xfd: number }, reverse: boolean): Loop {
  const at = (word: number): number => Math.round((frames * word) / SPAN);
  const end = at(words.end ?? SPAN);
  const loop = at(words.loop);
  const first = loop >= end ? 0 : loop;
  const most = Math.floor((Math.floor((end - first) / 2) * Math.min(words.xfd, SPAN)) / SPAN);
  return { first, end, fade: Math.min(most, reverse ? frames - end : first), reverse };
}

/** What sounds with the cursor at `at` in the loop. */
export function loopValue(source: (frame: number) => number, { first, end, fade, reverse }: Loop, at: number): number {
  const t = fade ? (reverse ? first + fade - at : at - (end - fade)) / fade : 0;
  if (t <= 0) return source(at);
  const comes = source(reverse ? at + (end - first) : at - (end - first));
  return (1 - t + BEND * t * (1 - t)) * source(at) + (t + BEND * t * (1 - t)) * comes;
}

/** The ideal output frame `n` of a forward loop. */
export function idealFrame(note: LoopNote, n: number): number {
  const loop = loopOf(note.frames, note, false);
  let at = n * note.step;
  if (at >= loop.end) at = loop.first + ((at - loop.end) % (loop.end - loop.first));
  return loopValue(note.source, loop, at);
}

/** A test signal: two tones under a rising level, so that no stretch of it is like another. */
export const tones = (rate: number, frames: number, low: number, high: number) => (frame: number) =>
  (0.25 + (0.2 * frame) / frames) * Math.sin((2 * Math.PI * low * frame) / rate) + 0.12 * Math.sin((2 * Math.PI * high * frame) / rate);
