import { expect, test } from 'vitest';
import { between, startsOf } from '../../src/firmware/explore/map/glide';
import { hitAt, layoutTiles, type Picture, type Rect } from '../../src/firmware/explore/map/layout-tiles';
import { WHOLE_MAP, type MapFocus } from '../../src/firmware/explore/map/map-focus';
import { squarify } from '../../src/firmware/explore/map/squarify';
import { atlas, names } from './code-map-fixture';

const size = { width: 800, height: 500 };
const picture = (focus: MapFocus) => layoutTiles(atlas(), focus, size, names);
const area = (rect: Rect) => rect.w * rect.h;
const within = (inner: Rect, outer: Rect) =>
  inner.x >= outer.x - 0.01 &&
  inner.y >= outer.y - 0.01 &&
  inner.x + inner.w <= outer.x + outer.w + 0.01 &&
  inner.y + inner.h <= outer.y + outer.h + 0.01;
const titles = (drawn: Picture) => drawn.frames.map((frame) => frame.title);

test.each([[[6, 6, 4, 3, 2, 2, 1]], [[100, 1, 1, 1]], [[5]], [Array.from({ length: 200 }, (_, i) => 200 - i)]])(
  'areas are in proportion to the weights and fill the rectangle: %j',
  (weights) => {
    const into = { x: 10, y: 20, w: 600, h: 400 };
    const rects = squarify(weights, into);
    const total = weights.reduce((a, b) => a + b, 0);
    for (const [at, rect] of rects.entries()) {
      expect(area(rect)).toBeCloseTo((weights[at]! / total) * area(into), 4);
      expect(within(rect, into)).toBe(true);
    }
  },
);

test.each<[string, MapFocus, string[], number]>([
  ['the whole map', WHOLE_MAP, ['DSP', 'around Demo filter', 'near 40', 'Main processor', 'Card'], 6],
  ['one processor', { level: 'processor', cpu: 'sharc' }, ['DSP', 'around Demo filter', 'near 40'], 4],
  ['one block', { level: 'block', cpu: 'sharc', block: 0 }, ['around Demo filter'], 3],
  ['a function, within its block', { level: 'function', cpu: 'coldfire', block: 0, entry: 0x100 }, ['Card'], 2],
])('%s shows its frames and tiles', (_name, focus, frames, tiles) => {
  const drawn = picture(focus);
  expect(titles(drawn)).toEqual(frames);
  expect(drawn.tiles).toHaveLength(tiles);
});

test('the same input gives the same picture, with each tile in its block and larger code on more area', () => {
  const drawn = picture(WHOLE_MAP);
  expect(picture(WHOLE_MAP)).toEqual(drawn);
  for (const tile of drawn.tiles) {
    const block = drawn.frames.find(
      (frame) =>
        frame.target.kind === 'block' && frame.target.cpu === tile.of.cpu && frame.target.block === tile.of.block,
    )!;
    expect(within(tile, block), tile.key).toBe(true);
  }
  const block = picture({ level: 'block', cpu: 'sharc', block: 0 }).tiles;
  expect(block.map((tile) => tile.of.entry)).toEqual([0x10, 0x30, 0x20]);
  expect(area(block[0]!)).toBeGreaterThan(area(block[1]!));
});

test('a click is on a tile, else on the block or processor there', () => {
  const drawn = picture(WHOLE_MAP);
  const tile = drawn.tiles[0]!;
  const block = drawn.frames[1]!;
  expect(hitAt(drawn, tile.x + 1, tile.y + 1)!.target).toEqual({ kind: 'function', of: tile.of });
  expect(hitAt(drawn, block.x + 2, block.y + 2)!.target).toEqual({ kind: 'block', cpu: 'sharc', block: 0 });
  expect(hitAt(drawn, 2, 2)!.target).toEqual({ kind: 'processor', cpu: 'sharc' });
  expect(hitAt(drawn, -5, -5)).toBeUndefined();
});

test('a tile glides from where it was, and a new one starts at its place', () => {
  const whole = picture(WHOLE_MAP);
  const block = picture({ level: 'block', cpu: 'sharc', block: 0 });
  expect(startsOf(whole, block)[0]).toBe(whole.tiles.find((tile) => tile.key === block.tiles[0]!.key));
  expect(startsOf(block, whole).at(-1)).toBe(whole.tiles.at(-1));
  const from = { x: 0, y: 0, w: 10, h: 10 };
  expect(between(from, { x: 10, y: 20, w: 30, h: 50 }, 0.5)).toEqual({ x: 5, y: 10, w: 20, h: 30 });
});
