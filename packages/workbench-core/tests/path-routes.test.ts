import { expect, test } from 'vitest';
import { topologies } from '@digi/devices/topology';
import { signalPath, type Path } from '../src/path/columns.ts';
import { routes, type Box, type Point } from '../src/path/routes.ts';

/** The boxes and frames as the page lays them out: three columns, tall and low steps, the sends a row down. */
function layout({ columns, frames }: Path) {
  const boxes = new Map<string, Box>();
  columns.forEach((column, at) => {
    const x = at * 178;
    let y = column.id === 'sends' ? 58 : 0;
    for (const step of column.steps) {
      const frame = frames.find((candidate) => candidate.members.includes(step.node.id));
      const first = frame?.members[0] === step.node.id;
      if (first) y += frame.title ? 22 : 6;
      const box = { x, y, w: 150, h: step.low ? 38 : 48, column: at };
      boxes.set(step.node.id, box);
      y += box.h + 10;
      if (frame?.members.at(-1) !== step.node.id) continue;
      const top = boxes.get(frame.members[0]!)!.y - (frame.title ? 22 : 6);
      boxes.set(frame.id, { x: x - 7, y: top, w: 164, h: y - 10 + 6 - top, column: at });
      y += 6;
    }
  });
  return boxes;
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
    const [along, across] = from[1] === to[1] ? ([0, 1] as const) : ([1, 0] as const);
    const way = Math.sign(to[along] - from[along]);
    const together = from[0] === start[0] && from[1] === start[1] && end[across] === from[across];
    if (!together || Math.sign(end[along] - start[along]) !== way) break;
    const shared = way * Math.min(way * to[along], way * end[along]);
    const split: Point = along === 0 ? [shared, from[1]] : [from[0], shared];
    for (const rest of [one, two]) {
      if (rest[0]![1][along] === shared) rest.shift();
      else rest[0] = [split, rest[0]![1]];
    }
  }
  return [one, two];
}

/** Whether two pieces run along each other over some length. */
function alongside([a, b]: Segment, [c, d]: Segment): boolean {
  return ([0, 1] as const).some((along) => {
    const across = along === 0 ? 1 : 0;
    if (a[across] !== b[across] || c[across] !== d[across] || a[across] !== c[across]) return false;
    const low = Math.max(Math.min(a[along], b[along]), Math.min(c[along], d[along]));
    return Math.min(Math.max(a[along], b[along]), Math.max(c[along], d[along])) - low > 0.5;
  });
}

const inside = (value: number, a: number, b: number) => value > Math.min(a, b) + 0.5 && value < Math.max(a, b) - 0.5;

/** Whether one piece goes through the other. A branch and a meeting are no crossing. */
function crosses([a, b]: Segment, [c, d]: Segment): boolean {
  const flat = a[1] === b[1];
  if (flat === (c[1] === d[1])) return false;
  const [h1, h2, v1, v2] = flat ? [a, b, c, d] : [c, d, a, b];
  return inside(v1[0], h1[0], h2[0]) && inside(h1[1], v1[1], v2[1]);
}

const views = Object.entries(topologies).flatMap(([device, topology]) =>
  Object.keys(topology.paths).map((kind) => ({ device, kind, topology })),
);

test.each(views)('no two lines of the resting picture cross or run along each other: $device, $kind', (view) => {
  const path = signalPath(view.topology, view.kind);
  const courses = routes(path.lines, layout(path)).map(segments);
  const bad = path.lines.flatMap((line, at) =>
    path.lines.slice(at + 1).flatMap((other, next) => {
      const two = courses[at + 1 + next]!;
      const [mine, theirs] = line.from === other.from ? apart(courses[at]!, two) : [courses[at]!, two];
      const share = line.to !== other.to && mine.some((a) => theirs.some((b) => alongside(a, b)));
      const cross = mine.some((a) => theirs.some((b) => crosses(a, b)));
      return share || cross ? [`${line.from}>${line.to} and ${other.from}>${other.to}`] : [];
    }),
  );
  expect(bad).toEqual([]);
});
