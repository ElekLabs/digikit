import { expect, test } from 'vitest';
import { topologies } from '@digi/devices/topology';
import { signalPath } from '../src/path/columns.ts';
import { routes, type Box, type Point } from '../src/path/routes.ts';

/** The boxes as the page lays them out: three columns, tall and low steps, the sends a row down. */
function layout(columns: ReturnType<typeof signalPath>['columns']) {
  return new Map(
    columns.flatMap((column, at) => {
      let y = column.id === 'sends' ? 58 : 0;
      return column.steps.map((step): [string, Box] => {
        if (step.heading) y += 22;
        const box = { x: at * 178, y, w: 150, h: step.low ? 38 : 48 };
        y += box.h + 10;
        return [step.node.id, box];
      });
    }),
  );
}

type Segment = [Point, Point];
const segments = (points: Point[]): Segment[] =>
  points
    .slice(1)
    .map((to, at): Segment => [points[at]!, to])
    .filter(([a, b]) => a[0] !== b[0] || a[1] !== b[1]);

/** What is left of two courses after the part that they run together from their start. */
function apart(a: Segment[], b: Segment[]): [Segment[], Segment[]] {
  const [one, two] = [[...a], [...b]];
  while (one.length && two.length) {
    const [[from, to], [start, end]] = [one[0]!, two[0]!];
    const axis = from[1] === to[1] ? 0 : 1;
    const way = Math.sign(to[axis] - from[axis]);
    const together =
      from[0] === start[0] && from[1] === start[1] && end[axis === 0 ? 1 : 0] === from[axis === 0 ? 1 : 0];
    if (!together || Math.sign(end[axis] - start[axis]) !== way) break;
    const shared = way * Math.min(way * to[axis], way * end[axis]);
    const split: Point = axis === 0 ? [shared, from[1]] : [from[0], shared];
    for (const rest of [one, two]) {
      if (rest[0]![1][axis] === shared) rest.shift();
      else rest[0] = [split, rest[0]![1]];
    }
  }
  return [one, two];
}

/** Whether two pieces run along each other over some length. A crossing does not count. */
function alongside([a, b]: Segment, [c, d]: Segment): boolean {
  for (const axis of [0, 1] as const) {
    const across = axis === 0 ? 1 : 0;
    if (a[across] !== b[across] || c[across] !== d[across] || a[across] !== c[across]) continue;
    const low = Math.max(Math.min(a[axis], b[axis]), Math.min(c[axis], d[axis]));
    const high = Math.min(Math.max(a[axis], b[axis]), Math.max(c[axis], d[axis]));
    if (high - low > 0.5) return true;
  }
  return false;
}

const views = Object.entries(topologies).flatMap(([device, topology]) =>
  Object.keys(topology.paths).map((kind) => ({ device, kind, topology })),
);

test.each(views)('lines to different targets never run along each other: $device, $kind', ({ topology, kind }) => {
  const { columns, across } = signalPath(topology, kind);
  const courses = routes(across, layout(columns)).map(segments);
  const shared = across.flatMap((line, at) =>
    across.slice(at + 1).flatMap((other, next) => {
      if (line.to === other.to) return [];
      const two = courses[at + 1 + next]!;
      const [mine, theirs] = line.from === other.from ? apart(courses[at]!, two) : [courses[at]!, two];
      return mine.some((piece) => theirs.some((another) => alongside(piece, another)))
        ? [`${line.from}>${line.to} and ${other.from}>${other.to}`]
        : [];
    }),
  );
  expect(shared).toEqual([]);
});
