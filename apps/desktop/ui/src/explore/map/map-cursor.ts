// The keyboard's place on the map: the blocks from outside, the functions from inside a block.
import type { Picture, Rect } from './layout-tiles';
import type { MapFocus, MapTarget } from './map-focus';

export interface CursorItem extends Rect {
  target: MapTarget;
  label: string;
}

export function cursorItems(picture: Picture, focus: MapFocus): CursorItem[] {
  if (focus.level === 'block' || focus.level === 'function')
    return picture.tiles.map((tile) => ({
      ...tile,
      target: { kind: 'function', of: tile.of },
      label: `${tile.of.title}, address ${tile.of.entry.toString(16)}`,
    }));
  return picture.frames.flatMap((frame) =>
    frame.target.kind === 'block' ? [{ ...frame, label: `${frame.title}, ${frame.count} functions` }] : [],
  );
}

export type Direction = 'ArrowLeft' | 'ArrowRight' | 'ArrowUp' | 'ArrowDown';

export const isDirection = (key: string): key is Direction =>
  key === 'ArrowLeft' || key === 'ArrowRight' || key === 'ArrowUp' || key === 'ArrowDown';

/** The item that way from `from`: the nearest one, what lies straight ahead first. `from` when there is none. */
export function neighbour(items: readonly Rect[], from: number, direction: Direction): number {
  const start = items[from];
  if (!start) return 0;
  const across = direction === 'ArrowLeft' || direction === 'ArrowRight';
  const sign = direction === 'ArrowRight' || direction === 'ArrowDown' ? 1 : -1;
  const centre = (rect: Rect) => [rect.x + rect.w / 2, rect.y + rect.h / 2] as const;
  const [x, y] = centre(start);
  let best = from;
  let least = Infinity;
  for (const [at, item] of items.entries()) {
    if (at === from) continue;
    // beyond the edge of the start, so that a move always gets somewhere else
    const gap = across
      ? sign > 0
        ? item.x - (start.x + start.w)
        : start.x - (item.x + item.w)
      : sign > 0
        ? item.y - (start.y + start.h)
        : start.y - (item.y + item.h);
    if (gap < -0.5) continue;
    const [cx, cy] = centre(item);
    const aside = across
      ? Math.max(0, item.y - (start.y + start.h), start.y - (item.y + item.h))
      : Math.max(0, item.x - (start.x + start.w), start.x - (item.x + item.w));
    const distance = Math.max(0, gap) + aside * 4 + Math.abs(across ? cy - y : cx - x) * 0.1;
    if (distance < least) {
      least = distance;
      best = at;
    }
  }
  return best;
}
