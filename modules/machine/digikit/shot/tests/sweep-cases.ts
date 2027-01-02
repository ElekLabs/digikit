// The cases of the sweep of SHOT's settings, the same for every voice: every combination of the ends of the markers, the
// crossfade, PLAY and TUNE, then seeded random settings whose knobs move while the note sounds.

/** The seeded numbers of a list: `from` to `below - 1` (the rig kit's `PyRandom`). */
export interface Rng {
  randRange(from: number, below: number): number;
}

/** Sample lengths in frames: the shortest, both sides of the block of 32, longer than any loop window, and longer than 16 bits count. */
export const LENGTHS = [1, 2, 3, 31, 32, 33, 100, 48000, 200_000] as const;

/** The parameter words (unit << 8). */
export interface Knobs {
  start: number;
  end: number;
  loop: number;
  xfd: number;
  play: number;
  pitch: number;
}

export interface Case {
  frames: number;
  channels: 1 | 2;
  /** the knobs at the note's start, then at each block that moves them */
  knobs: Knobs;
  moves: { block: number; knobs: Knobs }[];
  blocks: number;
}

const FULL = 127 << 8;
const PLAYS = [0, 1, 2, 3, 6, 7].map((mode) => mode << 8);
const CORNERS: Record<keyof Knobs, readonly number[]> = {
  // 32504: a handful of frames before the end of a long sample
  start: [0, 32504],
  loop: [0, 8192, FULL],
  end: [0, 16384, FULL],
  xfd: [0, FULL],
  play: PLAYS,
  pitch: [0, 16384, FULL],
};

function corners(): Knobs[] {
  let all: Partial<Knobs>[] = [{}];
  for (const [name, values] of Object.entries(CORNERS)) all = all.flatMap((k) => values.map((v) => ({ ...k, [name]: v })));
  return all as Knobs[];
}

/** One seed gives one list: a case is named by its place in it. */
export function sweepCases(rng: Rng, random = 300): Case[] {
  const pick = <T>(of: readonly T[]): T => of[rng.randRange(0, of.length)]!;
  // any word, with the ends more often than chance gives them
  const word = (): number => pick([0, FULL, rng.randRange(0, FULL + 1), rng.randRange(0, FULL + 1), rng.randRange(32256, FULL + 1)]);
  const knobs = (): Knobs => ({ start: word(), end: word(), loop: word(), xfd: word(), play: pick(PLAYS), pitch: word() });
  const sample = (): Pick<Case, 'frames' | 'channels'> => ({ frames: pick(LENGTHS), channels: pick([1, 2] as const) });
  // at the highest TUNE the corner then drops to the lowest: the largest fall of the rate in one block
  const cornered = corners().map(
    (k): Case => ({ ...sample(), knobs: k, moves: k.pitch === FULL ? [{ block: 3, knobs: { ...k, pitch: 0 } }] : [], blocks: 5 }),
  );
  const moved = Array.from({ length: random }, (): Case => {
    const first = knobs();
    // a move changes one or two knobs, as a hand or a lock does
    let last = first;
    const moves = [2, 4, 7].map((block) => {
      const next = knobs();
      const names = [pick(Object.keys(next) as (keyof Knobs)[]), pick(Object.keys(next) as (keyof Knobs)[])];
      last = { ...last, ...Object.fromEntries(names.map((n) => [n, next[n]])) };
      return { block, knobs: last };
    });
    return { ...sample(), knobs: first, moves, blocks: 12 };
  });
  return [...cornered, ...moved];
}

export const describeCase = (c: Case, at: number): string => `case ${at}: ${JSON.stringify(c)}`;
