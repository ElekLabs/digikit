// Where everything of the map is, for one focus and one size. The same input gives the same picture.
import type { AtlasBlock, AtlasFunction, AtlasProcessor, CodeAtlas, FunctionKey } from './code-atlas';
import { scopeOf, type MapFocus, type MapTarget } from './map-focus';
import { squarify, type Rect } from './squarify';

export type { Rect };

export interface Size {
  width: number;
  height: number;
}

/** A processor or a block, with its heading. */
export interface Frame extends Rect {
  target: Exclude<MapTarget, { kind: 'function' }>;
  title: string;
  count: number;
  /** The height that is left for the heading; 0 when there is no room. */
  heading: number;
}

export interface Tile extends Rect {
  key: FunctionKey;
  of: AtlasFunction;
}

export interface Picture extends Size {
  frames: Frame[];
  tiles: Tile[];
}

export const PROCESSOR_HEADING = 22;
const BLOCK_HEADING = 14;
const GAP = 8;
/** A processor gets no less of the width than this. */
const MIN_SHARE = 0.25;

/** Area grows with the size of the code, less than in proportion, so that the small ones can still be hit. */
export const tileWeight = (size: number) => size ** 0.8 + 8;

const bySize = (a: AtlasFunction, b: AtlasFunction) => b.size - a.size || a.entry - b.entry;
const weightOf = (functions: readonly AtlasFunction[]) =>
  functions.reduce((sum, item) => sum + tileWeight(item.size), 0);
const inside = (rect: Rect, top: number, inset: number): Rect => ({
  x: rect.x + inset,
  y: rect.y + top,
  w: Math.max(0, rect.w - 2 * inset),
  h: Math.max(0, rect.h - top - inset),
});

export function layoutTiles(
  atlas: CodeAtlas,
  focus: MapFocus,
  size: Size,
  processorName: Record<string, string>,
): Picture {
  const picture: Picture = { ...size, frames: [], tiles: [] };
  const scope = scopeOf(focus);
  const whole: Rect = { x: 0, y: 0, w: size.width, h: size.height };
  const block = scope.level === 'block' ? atlas.block(scope.cpu, scope.block) : undefined;
  if (block) {
    placeBlock(picture, block, whole, PROCESSOR_HEADING);
    return picture;
  }
  const shown = atlas.processors.filter((processor) => scope.level !== 'processor' || processor.cpu === scope.cpu);
  for (const [processor, rect] of shares(shown, whole)) {
    picture.frames.push({
      ...rect,
      target: { kind: 'processor', cpu: processor.cpu },
      title: processorName[processor.cpu] ?? processor.cpu,
      count: processor.count,
      heading: PROCESSOR_HEADING,
    });
    const blocks = processor.blocks
      .map((made) => ({ made, weight: weightOf(made.functions) }))
      .toSorted((a, b) => b.weight - a.weight || a.made.index - b.made.index);
    const rects = squarify(
      blocks.map((item) => item.weight),
      inside(rect, PROCESSOR_HEADING, 0),
    );
    for (const [at, { made }] of blocks.entries()) {
      const place = rects[at]!;
      placeBlock(picture, made, place, place.w > 50 && place.h > 30 ? BLOCK_HEADING : 0);
    }
  }
  return picture;
}

function placeBlock(picture: Picture, block: AtlasBlock, rect: Rect, heading: number): void {
  picture.frames.push({
    ...rect,
    target: { kind: 'block', cpu: block.cpu, block: block.index },
    title: block.name,
    count: block.functions.length,
    heading,
  });
  const functions = block.functions.toSorted(bySize);
  const inset = Math.min(1.5, rect.w / 20, rect.h / 20);
  const rects = squarify(
    functions.map((item) => tileWeight(item.size)),
    inside(rect, heading || inset, inset),
  );
  for (const [at, item] of functions.entries()) picture.tiles.push({ ...rects[at]!, key: item.key, of: item });
}

/** The processors side by side, or one above the other in a tall picture. */
function shares(processors: readonly AtlasProcessor[], whole: Rect): [AtlasProcessor, Rect][] {
  if (!processors.length) return [];
  // the square root: a processor with a tenth of the code is still a place to look into
  const roots = processors.map((processor) =>
    Math.sqrt(processor.blocks.reduce((sum, block) => sum + weightOf(block.functions), 0)),
  );
  const total = roots.reduce((sum, root) => sum + root, 0) || 1;
  const wanted = roots.map((root) => Math.max(MIN_SHARE, root / total));
  const given = wanted.reduce((sum, share) => sum + share, 0);
  const across = whole.w >= whole.h;
  const length = (across ? whole.w : whole.h) - GAP * (processors.length - 1);
  let at = 0;
  return processors.map((processor, i) => {
    const part = (length * wanted[i]!) / given;
    const rect = across ? { ...whole, x: at, w: part } : { ...whole, y: at, h: part };
    at += part + GAP;
    return [processor, rect];
  });
}

export const holds = (rect: Rect, x: number, y: number) =>
  x >= rect.x && x < rect.x + rect.w && y >= rect.y && y < rect.y + rect.h;

/** What a click at a point of the picture is on: a tile, else the smallest frame there. */
export function hitAt(picture: Picture, x: number, y: number): { tile?: Tile; target: MapTarget } | undefined {
  const tile = picture.tiles.find((item) => holds(item, x, y));
  if (tile) return { tile, target: { kind: 'function', of: tile.of } };
  // a block lies inside its processor and comes after it
  const frame = picture.frames.findLast((item) => holds(item, x, y));
  return frame && { target: frame.target };
}
