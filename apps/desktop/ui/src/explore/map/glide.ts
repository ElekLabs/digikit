// The way of the tiles from one picture to the next.
import type { Picture, Rect } from './layout-tiles';

export const GLIDE_MS = 420;

export const eased = (part: number) => 1 - (1 - Math.min(1, Math.max(0, part))) ** 3;

/** Where each tile of `from` was, for the tiles of `to`, in their order; a tile that is new starts at its place. */
export function startsOf(from: Picture | undefined, to: Picture): Rect[] {
  const before = new Map(from?.tiles.map((tile) => [tile.key, tile]));
  return to.tiles.map((tile) => before.get(tile.key) ?? tile);
}

export const between = (from: Rect, to: Rect, part: number): Rect => ({
  x: from.x + (to.x - from.x) * part,
  y: from.y + (to.y - from.y) * part,
  w: from.w + (to.w - from.w) * part,
  h: from.h + (to.h - from.h) * part,
});
