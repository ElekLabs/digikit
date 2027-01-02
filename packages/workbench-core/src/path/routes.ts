// The course of the lines between boxes, in right angles. Lines to different targets may cross and never run
// along each other; the lines that fan out from one box run together up to where they split.
import { risers, type Riser } from './risers.ts';

export interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}

export type Point = [number, number];

/** A line leaves a box above its middle and enters below it, so that no line in and no line out read as one. */
const LEAVE = 0.35;
const ENTER = 0.65;
/** The gap between two columns where only one column is there to measure. */
const GAP = 28;
/** Lines that pass a column to a box below the first row each have a height of their own above all boxes. */
const STRIP = { first: 6, step: 8 };

/** One course for each line, in order; none for a line whose box is not there. */
export function routes(lines: readonly { from: string; to: string }[], boxes: ReadonlyMap<string, Box>): Point[][] {
  const lefts = [...new Set([...boxes.values()].map((box) => Math.round(box.x)))].toSorted((a, b) => a - b);
  const columnOf = (box: Box) => lefts.indexOf(Math.round(box.x));
  const rights = lefts.map((left) =>
    Math.max(...[...boxes.values()].filter((b) => Math.round(b.x) === left).map((b) => b.x + b.w)),
  );
  const gap = lefts.length > 1 ? lefts[1]! - rights[0]! : GAP;
  const top = Math.min(...[...boxes.values()].map((box) => box.y));
  const drawn = lines.flatMap((line, at) => {
    const from = boxes.get(line.from);
    const to = boxes.get(line.to);
    return from && to
      ? [{ ...line, at, source: from, target: to, column: [columnOf(from), columnOf(to)] as [number, number] }]
      : [];
  });
  const up = risers(drawn);
  /** The targets of passing lines that are not in the first row. */
  const below = [
    ...new Set(drawn.filter((l) => l.column[1] - l.column[0] > 1 && l.target.y > top + 1).map((l) => l.to)),
  ];

  const out: Point[][] = lines.map(() => []);
  drawn.forEach((line, index) => {
    const { source, target, to } = line;
    const x = ({ gap: column, lane, of }: Riser) => rights[column]! + (gap * (lane + 1)) / (of + 1);
    const [y1, y2] = [source.y + source.h * LEAVE, target.y + target.h * ENTER];
    const [first, second] = up[index]!;
    const points: Point[] = [
      [source.x + source.w, y1],
      [x(first!), y1],
    ];
    if (second) {
      const passing = below.includes(to) ? top + STRIP.first + STRIP.step * below.indexOf(to) : y2;
      points.push([x(first!), passing], [x(second), passing], [x(second), y2]);
    } else points.push([x(first!), y2]);
    const sameColumn = line.column[0] === line.column[1];
    points.push([sameColumn ? target.x + target.w : target.x, y2]);
    out[line.at] = points;
  });
  return out;
}
