// The main way stands at the left: a layout that put it at the right is turned over, which crosses nothing new.
import type { Places, Point, Rect } from './layout.ts';

/** `boxes`: the ids of the boxes of the main way. */
export function mainAtLeft(places: Places, boxes: readonly string[]): Places {
  const centres = boxes.map((id) => places.boxes[id]![0] + places.boxes[id]![2] / 2).toSorted((a, b) => a - b);
  if (!((centres[centres.length >> 1] ?? 0) > places.width / 2)) return places;
  const rect = ([x, y, w, h]: Rect): Rect => [places.width - x - w, y, w, h];
  const point = ([x, y]: Point): Point => [places.width - x, y];
  const each = <T>(of: Record<string, T>, turn: (value: T) => T) =>
    Object.fromEntries(Object.entries(of).map(([key, value]) => [key, turn(value)]));
  return {
    ...places,
    boxes: each(places.boxes, rect),
    frames: each(places.frames, rect),
    lines: each(places.lines, (points) => points.map(point)),
  };
}
