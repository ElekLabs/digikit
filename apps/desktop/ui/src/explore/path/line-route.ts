// The course of one line between two boxes: right angles, in the gaps between the columns.
import type { Rect } from '../map/layout-tiles';

/** How far beside a box a line runs: the skip inside a column, and the riser to another column. The gap is 28. */
const SKIP = 7;
const RISER = 20;

/** Into the gap beside the first box, along it, then straight into the second. */
export function lineRoute(from: Rect, to: Rect): string {
  const [y1, y2] = [from.y + from.h / 2, to.y + to.h / 2];
  const out = from.x + from.w;
  // in one column: out of the right side and back in
  if (Math.abs(from.x - to.x) < 1) return `M${out} ${y1}H${out + SKIP}V${y2}H${to.x + to.w}`;
  return `M${out} ${y1}H${out + RISER}V${y2}H${to.x}`;
}
