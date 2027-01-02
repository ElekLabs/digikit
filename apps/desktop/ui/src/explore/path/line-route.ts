// The course of one line between two boxes: right angles, in the gaps between the columns.
import type { Riser } from '@digi/workbench-core/path/risers.ts';
import type { Rect } from '../map/layout-tiles';

/** The gap between two columns, as the CSS has it. */
const GAP = 28;

/** A line leaves a box above its middle and enters below it, so that no line in and no line out read as one. */
const LEAVE = 0.35;
export const ENTER = 0.65;

const inGap = ({ lane, of }: Riser) => Math.round((GAP * (lane + 1)) / (of + 1));

/** Into the gap beside the first box, along a riser, into the second. A line that passes a column does so at `passing`. */
export function lineRoute(from: Rect, to: Rect, [first, second]: readonly Riser[], passing: number): string {
  const [y1, y2] = [from.y + from.h * LEAVE, to.y + to.h * ENTER];
  const out = from.x + from.w;
  const start = `M${out} ${y1}H${out + inGap(first!)}`;
  // in one column: out of the right side and back in
  if (Math.abs(from.x - to.x) < 1) return `${start}V${y2}H${to.x + to.w}`;
  if (!second) return `${start}V${y2}H${to.x}`;
  return `${start}V${passing}H${to.x - GAP + inGap(second)}V${y2}H${to.x}`;
}
