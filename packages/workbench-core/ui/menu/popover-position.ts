// Where a popover goes: below its anchor or beside it, flipped when there is no room, then clamped into the viewport. Plain rectangles in,
// so it needs no DOM and does not depend on CSS anchor positioning.
export interface Box {
  left: number;
  top: number;
  width: number;
  height: number;
}
export type Placement = 'below' | 'right';

const GAP = 4;
const EDGE = 8;

const clamp = (value: number, min: number, max: number) => Math.max(min, Math.min(value, Math.max(min, max)));

export function placePopover(
  anchor: Box,
  size: { width: number; height: number },
  viewport: { width: number; height: number },
  placement: Placement,
): { left: number; top: number } {
  const right = anchor.left + anchor.width;
  const bottom = anchor.top + anchor.height;
  let left: number;
  let top: number;
  if (placement === 'below') {
    left = anchor.left;
    top = bottom + GAP;
    if (top + size.height > viewport.height - EDGE && anchor.top - GAP - size.height >= EDGE) {
      top = anchor.top - GAP - size.height;
    }
  } else {
    left = right + GAP;
    top = anchor.top - 5;
    if (left + size.width > viewport.width - EDGE && anchor.left - GAP - size.width >= EDGE) {
      left = anchor.left - GAP - size.width;
    }
  }
  return {
    left: clamp(left, EDGE, viewport.width - EDGE - size.width),
    top: clamp(top, EDGE, viewport.height - EDGE - size.height),
  };
}
