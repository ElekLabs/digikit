import { expect, test } from 'vitest';
import { topologies } from '@digi/devices/topology';
import type { Point, Rect } from '../src/path/layout.ts';
import { pictureOf, type Picture } from '../src/path/picture.ts';
import { picturesOf } from '../src/path/sources.ts';

const pictures = Object.entries(topologies).flatMap(([device, topology]) =>
  picturesOf(topology).map((source) => ({
    view: `${device} ${source}`,
    picture: pictureOf(topology, device, source)!,
  })),
);

type Segment = [Point, Point];
const segments = (points: Point[]): Segment[] => points.slice(1).map((to, at): Segment => [points[at]!, to]);

/** Each two lines of a picture, with their pieces. */
function pairs({ lines }: Picture) {
  return lines.flatMap((a, at) =>
    lines.slice(at + 1).map((b) => ({ a, b, one: segments(a.points), two: segments(b.points) })),
  );
}

/** Whether two pieces run on top of each other over some length. */
function onTop([a, b]: Segment, [c, d]: Segment): boolean {
  return ([0, 1] as const).some((along) => {
    const across = along === 0 ? 1 : 0;
    if (a[across] !== b[across] || c[across] !== d[across] || Math.abs(a[across] - c[across]) >= 2) return false;
    const low = Math.max(Math.min(a[along], b[along]), Math.min(c[along], d[along]));
    return Math.min(Math.max(a[along], b[along]), Math.max(c[along], d[along])) - low > 0;
  });
}

const within = (value: number, a: number, b: number) => value > Math.min(a, b) && value < Math.max(a, b);

function crosses([a, b]: Segment, [c, d]: Segment): boolean {
  const flat = a[1] === b[1];
  if (flat === (c[1] === d[1])) return false;
  const [h1, h2, v1, v2] = flat ? [a, b, c, d] : [c, d, a, b];
  return within(v1[0], h1[0], h2[0]) && within(h1[1], v1[1], v2[1]);
}

const overlaps = ([x, y, w, h]: Rect, [x2, y2, w2, h2]: Rect) => x < x2 + w2 && x2 < x + w && y < y2 + h2 && y2 < y + h;

test.each(pictures)('lines with different targets never run on top of each other: $view', ({ picture }) => {
  const bad = pairs(picture).filter(
    ({ a, b, one, two }) => a.to !== b.to && one.some((piece) => two.some((other) => onTop(piece, other))),
  );
  expect(bad.map(({ a, b }) => `${a.from}>${a.to} and ${b.from}>${b.to}`)).toEqual([]);
});

/** The crossings that the layout could not avoid; a change of the topology or the layout states its own. */
const crossings: Record<string, number> = { 'syntakt analog': 1, 'syntakt digital': 1, 'syntakt input.lr': 1 };

test.each(pictures)('lines cross no more often than they did: $view', ({ view, picture }) => {
  const found = pairs(picture).flatMap(({ one, two }) =>
    one.flatMap((piece) => two.filter((other) => crosses(piece, other))),
  );
  expect(found).toHaveLength(view in crossings ? crossings[view]! : 0);
});

test.each(pictures)('no box and no frame lies on another, and a frame holds its boxes: $view', ({ picture }) => {
  const framed = new Set(picture.frames.flatMap((frame) => frame.members));
  const boxesOf = (members: string[]) => picture.boxes.filter((box) => members.includes(box.node.id)).map((b) => b.at);
  /** What stands beside each other: the frames and the boxes outside them, and the boxes inside each frame. */
  const rows = [
    [
      ...picture.frames.map((frame) => frame.at),
      ...picture.boxes.filter((box) => !framed.has(box.node.id)).map((box) => box.at),
    ],
    ...picture.frames.map((frame) => boxesOf(frame.members)),
  ];
  for (const row of rows) expect(row.flatMap((a, at) => row.slice(at + 1).filter((b) => overlaps(a, b)))).toEqual([]);
  for (const {
    at: [x, y, w, h],
    members,
  } of picture.frames)
    for (const [bx, by, bw, bh] of boxesOf(members))
      expect(bx >= x && by >= y && bx + bw <= x + w && by + bh <= y + h).toBe(true);
});

/** The x of the middle of a box. */
const centre = ([x, , w]: Rect) => x + w / 2;

test.each(pictures)('the main way stands at the left and its long run is straight: $view', ({ view, picture }) => {
  const at = new Map(picture.boxes.map((box) => [box.node.id, box.at]));
  const main = picture.lines.filter((line) => line.main);
  /** The lines of the main way that step sideways: where a second way joins it. */
  const bent = main.filter((line) => centre(at.get(line.from)!) !== centre(at.get(line.to)!));
  expect(bent.length).toBeLessThanOrEqual(view === 'syntakt analog' ? 2 : 0);
  expect(centre(at.get(main[0]!.to)!)).toBeLessThanOrEqual(picture.width / 2);
  // it fits beside the list in a window of 1200 px
  expect(picture.width).toBeLessThanOrEqual(580);
});

test.each(pictures)('each box is drawn once, and one in a frame counts from its corner: $view', ({ picture }) => {
  const drawn = picture.parts.flatMap((part) =>
    part.frame
      ? part.boxes.map(({ node, at: [x, y] }) => [node.id, part.frame.at[0] + x, part.frame.at[1] + y])
      : [[part.box.node.id, part.box.at[0], part.box.at[1]]],
  );
  const placed = picture.boxes.map(({ node, at: [x, y] }) => [node.id, x, y]);
  expect(drawn.toSorted()).toEqual(placed.toSorted());
});
