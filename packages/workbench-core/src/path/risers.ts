// Where the lines of the picture run up and down. A gap is the room right of a column. Two lines share a riser
// there only when they have the same target, or when they fan out from one box that alone feeds their targets.

export interface Line {
  from: string;
  to: string;
  /** The columns of the two boxes. */
  column: [number, number];
}

/** One riser of a line: its gap, and which of the gap's risers it is, counted from the left. */
export interface Riser {
  gap: number;
  lane: number;
  of: number;
}

/** The gaps that a line runs through: one, or two when it passes a column. */
function gapsOf({ column: [from, to] }: Line): number[] {
  return to - from > 1 ? [from, to - 1] : [from];
}

/** For each line its risers, in the order of `lines`. */
export function risers(lines: readonly Line[]): Riser[][] {
  const gaps = new Map<number, string[]>();
  const keys = lines.map((line) =>
    gapsOf(line).map((gap) => {
      const here = lines.filter((other) => gapsOf(other).includes(gap));
      const fan = here.filter((other) => other.from === line.from);
      const alone = fan.every((own) => here.every((other) => other.to !== own.to || other.from === own.from));
      const key = fan.length > 1 && alone ? `from ${line.from}` : `to ${line.to}`;
      const known = gaps.get(gap) ?? [];
      if (!known.includes(key)) gaps.set(gap, [...known, key]);
      return { gap, key };
    }),
  );
  return keys.map((own) =>
    own.map(({ gap, key }) => ({ gap, lane: gaps.get(gap)!.indexOf(key), of: gaps.get(gap)!.length })),
  );
}
