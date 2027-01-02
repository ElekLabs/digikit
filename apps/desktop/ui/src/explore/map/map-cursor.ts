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
