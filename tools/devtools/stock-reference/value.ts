// The word of the firmware that holds a knob's value: how it is found in memory and how its reads become knob positions.

export interface Value {
  /** The address of the halfword. */
  at: number;
  /** What it holds at the two ends of the knob. */
  lo: number;
  hi: number;
}

/** The halfword at `at` of the aligned word that holds it. */
export const halfword = (word: number, at: number): number => (word >>> (at & 2 ? 0 : 16)) & 0xffff;

/** The halfwords of aligned words that start at `from`, by address. */
export function halfwords(from: number, words: number[]): Map<number, number> {
  return new Map(
    words.flatMap((word, i) => [
      [from + 4 * i, halfword(word, 0)],
      [from + 4 * i + 2, halfword(word, 2)],
    ]),
  );
}

/** The addresses whose value rose with a turn up and fell with a turn down. */
export function followers(before: Map<number, number>, up: Map<number, number>, down: Map<number, number>): number[] {
  return [...up].filter(([at, value]) => value > before.get(at)! && value > down.get(at)!).map(([at]) => at);
}

/** The first candidate that holds more at the top of the knob than at its bottom, with what it holds there; a counter does not. */
export function atEnds(
  candidates: number[],
  top: Map<number, number>,
  bottom: Map<number, number>,
  seen: Map<number, number>,
): Value | undefined {
  const at = candidates.find((a) => {
    const [hi, lo, value] = [top.get(a)!, bottom.get(a)!, seen.get(a)!];
    return hi > lo && value >= lo && value <= hi;
  });
  return at === undefined ? undefined : { at, lo: bottom.get(at)!, hi: top.get(at)! };
}

/** The knob position, 0 to 1, of each read of the aligned word that holds the value. */
export const positions = (words: number[], { at, lo, hi }: Value): number[] =>
  words.map((word) => Math.min(1, Math.max(0, (halfword(word, at) - lo) / (hi - lo))));
