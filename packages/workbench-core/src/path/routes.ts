// The course of the lines between boxes, in right angles. Lines to different targets may cross and never run
// along each other; the lines that fan out from one box run together up to where they split.
import { risers, type Riser } from './risers.ts';

export interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
  /** The column it stands in, from the left. */
  column: number;
}

export type Point = [number, number];

/** A line leaves a box above its middle and enters below it, so that no line in and no line out read as one. */
const LEAVE = 0.35;
const ENTER = 0.65;
/** The gap between two columns where only one column is there to measure. */
const GAP = 28;
/** A line that passes a column to a box below the first row goes under all boxes, each on its own height. */
const UNDER = { first: 12, step: 8 };

/** One course for each line, in order; none for a line whose box is not there. */
export function routes(lines: readonly { from: string; to: string }[], boxes: ReadonlyMap<string, Box>): Point[][] {
  const all = [...boxes.values()];
  const count = Math.max(0, ...all.map((box) => box.column)) + 1;
  const inColumn = (column: number) => all.filter((box) => box.column === column);
  const rights = Array.from({ length: count }, (_, at) => Math.max(...inColumn(at).map((box) => box.x + box.w)));
  const gap = count > 1 ? Math.min(...inColumn(1).map((box) => box.x)) - rights[0]! : GAP;
  const top = Math.min(...all.map((box) => box.y));
  const bottom = Math.max(...all.map((box) => box.y + box.h));
  const out: Point[][] = lines.map(() => []);

  const drawn = lines.flatMap((line, at) => {
    const source = boxes.get(line.from);
    const target = boxes.get(line.to);
    if (!source || !target) return [];
    // from a box or frame to the one right under it: straight down
    const under = source.column === target.column && target.y - (source.y + source.h) >= 0;
    const between = inColumn(source.column).some((b) => b.y >= source.y + source.h && b.y + b.h <= target.y);
    if (under && !between) {
      const x = source.x + source.w / 2;
      out[at] = [
        [x, source.y + source.h],
        [x, target.y],
      ];
      return [];
    }
    return [{ ...line, at, source, target, column: [source.column, target.column] as [number, number] }];
  });
  // the riser of a higher target stands left of the riser of a lower one, so that their lines do not cross
  drawn.sort((a, b) => a.target.y - b.target.y);
  const up = risers(drawn);
  const below = [
    ...new Set(drawn.filter((l) => l.column[1] - l.column[0] > 1 && l.target.y > top + 1).map((l) => l.to)),
  ];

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
      const passing = below.includes(to) ? bottom + UNDER.first + UNDER.step * below.indexOf(to) : y2;
      points.push([x(first!), passing], [x(second), passing], [x(second), y2]);
    } else points.push([x(first!), y2]);
    const sameColumn = line.column[0] === line.column[1];
    points.push([sameColumn ? target.x + target.w : target.x, y2]);
    out[line.at] = points;
  });
  return out;
}
