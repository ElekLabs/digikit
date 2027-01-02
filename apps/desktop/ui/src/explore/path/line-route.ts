// The course of one line between two boxes: right angles, in the gaps between the columns.
import type { Rect } from '../map/layout-tiles';

/** The gap between two columns, and how far beside a box a line runs: a skip inside a column, a riser to another. */
const GAP = 28;
const SKIP = 7;
const RISER = 20;

/** Into the gap beside the first box, along it, into the second. A line that passes a column does so at `passing`. */
export function lineRoute(from: Rect, to: Rect, passing: number): string {
  const [y1, y2] = [from.y + from.h / 2, to.y + to.h / 2];
  const out = from.x + from.w;
  // in one column: out of the right side and back in
  if (Math.abs(from.x - to.x) < 1) return `M${out} ${y1}H${out + SKIP}V${y2}H${to.x + to.w}`;
  if (to.x - out <= GAP + 1) return `M${out} ${y1}H${out + RISER}V${y2}H${to.x}`;
  return `M${out} ${y1}H${out + RISER}V${passing}H${to.x - GAP + RISER}V${y2}H${to.x}`;
}
