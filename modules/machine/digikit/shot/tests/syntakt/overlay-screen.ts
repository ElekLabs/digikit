// The overlay of SHOT's controls page on the screen (sdk/include/dk/page/widgets.h): the tune box at the canvas origin and the slot box 76 px right of it, both 22 x 17. The tune
// box is a solid frame; the slot box is solid for a slot that holds a sample and dotted (every second pixel of its frame) for an empty one.
export const BOX = { w: 22, h: 17, slotDx: 76 } as const;

export interface Spot {
  x: number;
  y: number;
}

/** Is a solid 22 x 17 frame at (x, y)? */
function solid(screen: boolean[][], x: number, y: number): boolean {
  const row = (r: number) => screen[y + r]!.slice(x, x + BOX.w).every(Boolean);
  const col = (c: number) => screen.slice(y, y + BOX.h).every((line) => line[x + c]);
  return row(0) && row(BOX.h - 1) && col(0) && col(BOX.w - 1);
}

/** Is a solid or dotted 22 x 17 frame at (x, y)? The dotted one lights the even pixels of its sides. */
function framed(screen: boolean[][], x: number, y: number): boolean {
  for (let n = 0; n < BOX.w; n += 2) if (!screen[y]![x + n] || !screen[y + BOX.h - 1]![x + n]) return false;
  for (let n = 2; n < BOX.h - 1; n += 2) if (!screen[y + n]![x] || !screen[y + n]![x + BOX.w - 1]) return false;
  return true;
}

/** The screen position of the tune box when the overlay is drawn: a solid frame with a slot frame 76 px right of it. */
export function overlayAt(screen: boolean[][]): Spot | undefined {
  for (let y = 0; y + BOX.h <= screen.length; y++)
    for (let x = 0; x + BOX.w + BOX.slotDx <= screen[0]!.length; x++)
      if (solid(screen, x, y) && framed(screen, x + BOX.slotDx, y)) return { x, y };
  return undefined;
}
