// Long loops and long fades, for every voice: what a voice puts out against the signal of loop-ideal.ts in double precision. The other case files have
// samples of at most 48,000 frames, or look only for reads outside the sample and for steps; a count of frames that does not fit 16 bits shows here alone.
// A case does not play its way to a place: it puts the cursor there, so that a fade of millions of frames takes a few blocks.
import { loopOf, loopValue, type Loop } from './loop-ideal.ts';

const BLOCK = 32;
const SPAN = 0x7f00;
/** The gain of every voice of SHOT (DK_SAMPLE_STOCK_GAIN). */
const GAIN = 0.4045;

/** The most frames of one mono sample on the Syntakt: the whole sample heap of `devices/syntakt.toml`. */
export const LONGEST = 32_465_920;

/**
 * The largest difference between a voice and the ideal signal, in full scale. The formats explain it: PCM16 samples (3e-5, cut to 16 bits in the peer voice's
 * mix), a straight line between two frames of the shortest tone (3e-5), and the place in a fade and its weights with 15 bits (1.5e-4 at a slope of 1.9).
 */
export const BOUND = 2.5e-4;

/** The sample: two tones whose periods no loop of a case is a multiple of, so that the two places of a fade differ. */
export const source = (frame: number): number => 0.5 * Math.sin((2 * Math.PI * frame) / 397) + 0.3 * Math.sin((2 * Math.PI * frame) / 1021);
export const pcm16 = (frame: number): number => Math.round(source(frame) * 32767);

export interface Words {
  end: number;
  loop: number;
  xfd: number;
}

export interface Step {
  /** puts the cursor at this frame before the step */
  seek?: number;
  words: Words;
  /** the words whose loop the step plays, when a change must wait for the next pass */
  holds?: Words;
  blocks: number;
}

export interface LongCase {
  name: string;
  frames: number;
  /** the rate of the sample; 48,000 plays frame for frame */
  hz: number;
  reverse: boolean;
  steps: Step[];
}

const word = (unit: number): number => unit << 8;
/** Half of the sample as a word: a word is not a unit here, 64 is a little more than half. */
const HALF = SPAN / 2;
const FWD_LOOP = (xfd: number): Words => ({ end: SPAN, loop: HALF, xfd });
/** In reverse the fade takes the frames behind END, so the loop is the lower half of the sample. */
const REV_LOOP = (xfd: number): Words => ({ end: HALF, loop: 0, xfd });
const words = (reverse: boolean, xfd: number): Words => (reverse ? REV_LOOP : FWD_LOOP)(word(xfd));

/** The places of a loop worth a look, in the order a pass goes through them; `edge` is where the fade starts. */
function places({ first, end, fade, reverse }: Loop): number[] {
  const edge = reverse ? first + fade : end - fade;
  const on = reverse ? -1 : 1;
  const from = reverse ? end - 9 : first + 8;
  const far = reverse ? first + 40 : end - 40;
  // -40000 and 32760: more than 16 bits of frames before the fade, and into it
  const around = [-40000, -40, fade / 2, 32760, 40000, fade - 200].map((by) => Math.floor(edge + on * by));
  return [from, ...around.filter((at) => at > first + 8 && at < end - 9), far];
}

function still(frames: number, reverse: boolean, xfd: number, hz = 48000): LongCase {
  const w = words(reverse, xfd);
  const steps = places(loopOf(frames, w, reverse)).map((seek) => ({ seek, words: w, blocks: 4 }));
  const pitch = hz === 48000 ? '' : `, sample rate ${hz}`;
  return { name: `${reverse ? 'reverse' : 'forward'}, ${frames} frames, XFD ${xfd}${pitch}`, frames, hz, reverse, steps };
}

/**
 * The longest fade that the words give on the longest sample, 10,821,640 frames: a loop and a fade that takes as many frames beside it, a third of the sample each.
 * The peer voice counts it in units of 256 frames.
 */
function longest(reverse: boolean): LongCase {
  // In reverse an END word whose frame a float32 holds: past 16,777,216 frames the SHARC voice takes a word's frame in float32, the peer voice in integers.
  const w: Words = reverse ? { end: 21675, loop: 0, xfd: word(127) } : { end: SPAN, loop: 10837, xfd: word(127) };
  const steps = places(loopOf(LONGEST, w, reverse)).map((seek) => ({ seek, words: w, blocks: 4 }));
  return { name: `${reverse ? 'reverse' : 'forward'}, the longest fade`, frames: LONGEST, hz: 48000, reverse, steps };
}

/** Four times the fade: with XFD 127 the loop is half of the sample and the fade a quarter of it. */
const FADES = [32767, 32768, 65534, 65535, 65536];
/** Twice the loop. */
const LENGTHS = [32767, 32768, 65535, 65536];
const MIDDLE = 4 * 65536;

function moved(reverse: boolean): LongCase[] {
  const at = (w: Words) => loopOf(MIDDLE, w, reverse);
  const long = words(reverse, 127);
  const short = words(reverse, 64);
  const on = reverse ? -1 : 1;
  const edgeOf = (l: Loop) => (l.reverse ? l.first + l.fade : l.end - l.fade);
  const from = reverse ? at(long).end - 9 : at(long).first + 8;
  const far = reverse ? at(long).first + 40 : at(long).end - 40;
  // a loop that begins elsewhere (forward) or ends there no more (reverse: the near marker is END)
  const other: Words = reverse ? { end: (3 * HALF) / 2, loop: 0, xfd: long.xfd } : { end: SPAN, loop: HALF / 2, xfd: long.xfd };
  const direction = reverse ? 'reverse' : 'forward';
  const c = (name: string, steps: Step[]): LongCase => ({ name: `${direction}, ${name}`, frames: MIDDLE, hz: 48000, reverse, steps });
  return [
    c('XFD moved deep in a fade waits for the next pass', [
      { seek: edgeOf(at(long)) + on * 40000, words: long, blocks: 2 },
      { words: short, holds: long, blocks: 2 },
      { seek: far, words: short, holds: long, blocks: 1 },
      { words: short, blocks: 3 },
      { seek: edgeOf(at(short)) + on * 20000, words: short, blocks: 3 },
    ]),
    c('XFD moved before the fade counts at once', [
      { seek: from, words: long, blocks: 2 },
      { words: short, blocks: 2 },
      { seek: edgeOf(at(long)) + on * 100, words: short, blocks: 2 },
      { seek: edgeOf(at(short)) + on * 20000, words: short, blocks: 2 },
    ]),
    c('the loop moved before the fade counts at once', [
      { seek: from, words: long, blocks: 2 },
      { words: other, blocks: 2 },
      { seek: edgeOf(at(other)) + on * 40000, words: other, blocks: 3 },
    ]),
  ];
}

export function longLoopCases(): LongCase[] {
  const both = [false, true];
  return both.flatMap((reverse) => [
      ...FADES.map((fade) => still(4 * fade, reverse, 127)),
      ...LENGTHS.map((length) => still(2 * length, reverse, 127)),
      ...[0, 1, 64].map((xfd) => still(MIDDLE, reverse, xfd)),
      ...[127, 64, 1].map((xfd) => still(LONGEST, reverse, xfd)),
      ...[33075, 62400].flatMap((hz) => [4 * 32768, MIDDLE, LONGEST].map((frames) => still(frames, reverse, 127, hz))),
      longest(reverse),
    ...moved(reverse),
  ]);
}

/** The PLAY word of a case: a loop with loop points, reverse or forward. */
export const playOf = (c: LongCase): number => word(c.reverse ? 6 : 7);

/** One step as a voice is to play it: the ideal output, and the place of the cursor at each of its values. */
export interface Played {
  values: number[];
  places: number[];
  /** the fade that sounds, in frames */
  fade: number;
}

/**
 * The ideal output of every step of the case. The first step of a case has a seek. `holdsLast`: in reverse the voice reads nothing past the last frame of the
 * loop, so a place between that frame and the end sounds as the frame (the peer voice; the SHARC voice interpolates there).
 */
export function idealSteps(c: LongCase, holdsLast: boolean): Played[] {
  let at = 0;
  return c.steps.map((step) => {
    const loop = loopOf(c.frames, step.holds ?? step.words, c.reverse);
    // the rate as the voices round it: Q16.16
    const rate = Math.floor((c.hz * 512 + 187) / 375) / 65536;
    const length = loop.end - loop.first;
    const played: Played = { values: [], places: [], fade: loop.fade };
    at = step.seek ?? at;
    for (let n = 0; n < step.blocks * BLOCK; n++) {
      played.places.push(at);
      played.values.push(GAIN * loopValue((f) => (32767 / 32768) * source(f), loop, holdsLast && c.reverse ? Math.min(at, loop.end - 1) : at));
      at += c.reverse ? -rate : rate;
      if (!c.reverse && at >= loop.end) at -= length;
      else if (c.reverse && at < loop.first) at += length;
    }
    return played;
  });
}

/**
 * The first step of a case in which `got` is further from the ideal than `bound` of the step's fade, or '' when none is; a pitched case counts from the second
 * block after a seek on.
 */
export function faultOf(c: LongCase, ideal: readonly Played[], got: readonly (readonly number[])[], bound: (fade: number) => number): string {
  // a pitched voice takes the frames before the cursor from the block before: after a seek its first block is not the signal yet
  const settle = c.hz === 48000 ? 0 : BLOCK;
  for (const [k, step] of c.steps.entries()) {
    const { values, places: at, fade } = ideal[k]!;
    const most = bound(fade);
    for (const [n, value] of values.entries()) {
      if (step.seek !== undefined && n < settle) continue;
      const off = Math.abs((got[k]![n] ?? Number.NaN) - value) / GAIN;
      if (!(off <= most)) return `${c.name}: off by ${off.toExponential(2)}, step ${k}, value ${n}, frame ${Math.floor(at[n]!)}: ${got[k]![n]} for ${value}`;
    }
  }
  return '';
}
