// Which names are written on the map, and where: only what has the room for it, in screen points.
import type { Projection } from './map-camera';
import type { Picture, Rect, Size } from './layout-tiles';

export interface Label {
  text: string;
  x: number;
  y: number;
  kind: 'processor' | 'block' | 'tile';
  /** The tile it is on. */
  tile?: number;
}

/** The width of one character, near enough for cutting a name to its place. */
const CHARACTER = 6.2;
const PADDING = 4;
const MOST = 500;

/** A path of dots says its last part on a tile; the page and the pointer have all of it. */
export const shortTitle = (title: string) => title.replace(/^(~?)(?:[\w]+\.)+(?=\w+$)/, '$1');

export function fitted(text: string, width: number): string {
  const room = Math.floor((width - 2 * PADDING) / CHARACTER);
  if (text.length <= room) return text;
  return room < 3 ? '' : `${text.slice(0, room - 1)}…`;
}

export function labelsFor(picture: Picture, map: Projection, surface: Size, unnamedToo: boolean): Label[] {
  const onScreen = (rect: Rect) => ({
    x: rect.x * map.sx + map.x,
    y: rect.y * map.sy + map.y,
    w: rect.w * map.sx,
    h: rect.h * map.sy,
  });
  const seen = (rect: Rect) =>
    rect.x < surface.width && rect.y < surface.height && rect.x + rect.w > 0 && rect.y + rect.h > 0;
  const labels: Label[] = [];
  const write = (rect: Rect, text: string, kind: Label['kind'], tile?: number) => {
    const cut = fitted(text, rect.w);
    if (cut && labels.length < MOST) labels.push({ text: cut, x: rect.x + PADDING, y: rect.y + 2, kind, tile });
  };
  for (const frame of picture.frames) {
    const rect = onScreen(frame);
    if (!frame.heading || !seen(rect)) continue;
    const count = frame.target.kind === 'processor' ? ` · ${frame.count.toLocaleString('en-US')} functions` : '';
    write(rect, `${frame.title}${count}`, frame.target.kind === 'processor' ? 'processor' : 'block');
  }
  for (const [at, tile] of picture.tiles.entries()) {
    // most tiles are too small to be written on: said first, for a map of thousands
    if (tile.w * map.sx <= 46 || tile.h * map.sy <= 16 || (!unnamedToo && !tile.of.named)) continue;
    const rect = onScreen(tile);
    if (seen(rect)) write(rect, shortTitle(tile.of.title), 'tile', at);
  }
  return labels;
}
