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

/** The ideal output frame `n` of a forward loop. */
export function idealFrame(note: LoopNote, n: number): number {
  const first = Math.round((note.frames * note.loop) / SPAN);
  const end = note.frames;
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
